//! Native pre-HUD HDR for VODKA. Ported from LARP Frontier RC12.8 (97bc033),
//! sov87/hdr-larp and clshortfuse/RenoDX. See shaders/hdr/README.md.
//! Only matching replacement pixel shaders receive b13 space50. A draw reads
//! fresh values so moving an F10 slider never changes a shader or PSO key.
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};

#[cfg(all(windows, feature = "native-hdr"))]
pub(crate) const PROGRAMS: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/hdr_programs.rs"));
#[cfg(not(all(windows, feature = "native-hdr")))]
pub(crate) const PROGRAMS: &[(&str, &[u8])] = &[];

pub(crate) const REGISTER: u32 = 13;
pub(crate) const SPACE: u32 = 50;
pub(crate) const WORDS: usize = 32;
pub(crate) const PQ: [&str; 2] = ["6c948c6e56430fb7", "76cf21306691cd0c"];

/// The shader's RenoDXConfig in register order. These are Frontier's neutral
/// look, RenoDX upgrade enabled, and one code step of fallback 10-bit dither.
/// A negative mapper disables grading and restores the game's PQ shoulder.
const DEFAULTS: [f32; WORDS] = [
    -1.0, 0.0, 203.0, 0.0, // mapper, display peak (automatic), scene white, heap index
    1.0, 1.0, 1.0, 1.0,    // exposure, highlights, shadows, contrast
    1.0, 1.0, 0.0, 0.0,    // saturation, highlight saturation, blowout, flare
    1.0, 1.0, 1.0, 0.0,    // hue correction, grade, vignette, flags
    100.0, 0.0, 0.0, 0.0,  // white clip, gamma, hue space, per-channel
    0.0, 1.0, 0.0, 1.0,    // restoration, saturation, grade hue, RenoDX upgrade
    1.0, 0.0, 0.0, 0.0,    // PQ dither, scene gradient removal, padding
    0.0, 0.0, 0.0, 0.0,
];

static OVERRIDES: [AtomicU32; WORDS] = [const { AtomicU32::new(f32::NAN.to_bits()) }; WORDS];
static READY: AtomicBool = AtomicBool::new(false);
static LAST_SCENE: AtomicU64 = AtomicU64::new(u64::MAX);
static LAST_PQ: AtomicU64 = AtomicU64::new(u64::MAX);
static SCENES: AtomicU64 = AtomicU64::new(0);
static ENCODERS: AtomicU64 = AtomicU64::new(0);

pub(crate) fn installed() {
    READY.store(true, Relaxed);
}

/// Accept only exposed knobs. Never allow an INI or a preset to supply a
/// descriptor index, flags, reserved words or a debug screenshot mapper.
fn bounded(field: usize, v: f32) -> Option<f32> {
    if !v.is_finite() {
        return None;
    }
    Some(match field {
        0 if v.fract() == 0.0 && (-1.0..=6.0).contains(&v) => v,
        1 if v > 0.0 => v.clamp(100.0, 10_000.0),
        2 => v.clamp(40.0, 1000.0),
        4 => v.clamp(0.05, 8.0),
        5..=9 | 24 => v.clamp(0.0, 4.0),
        10..=12 | 19..=23 => v.clamp(0.0, 1.0),
        13 | 14 => v.clamp(0.0, 2.0),
        16 => v.clamp(1.0, 500.0),
        17 | 18 => v.round().clamp(0.0, 2.0),
        _ => return None,
    })
}

pub fn ask(field: u8, value: Option<f64>) {
    let i = usize::from(field);
    let Some(slot) = OVERRIDES.get(i) else { return };
    let v = value.and_then(|v| bounded(i, v as f32)).unwrap_or(f32::NAN);
    slot.store(v.to_bits(), Relaxed);
}

fn values() -> [f32; WORDS] {
    std::array::from_fn(|i| {
        let v = f32::from_bits(OVERRIDES[i].load(Relaxed));
        if v.is_finite() { v } else { DEFAULTS[i] }
    })
}

fn pack(mut v: [f32; WORDS], display: f32, heap: u32, active: bool) -> [u32; WORDS] {
    let enable = active && v[0] >= 0.0;
    v[0] = v[0].max(0.0);
    v[1] = if v[1] > 0.0 { v[1] } else { display.clamp(100.0, 10000.0) };
    v[2] = v[2].min(v[1]);
    v[15] = if enable { 1.0 } else { 0.0 };
    if !enable {
        v[24] = 0.0;
    }
    let mut words = v.map(f32::to_bits);
    words[3] = heap;
    words
}

/// Require both halves of the port. If the game switches to an unknown
/// composite, the PQ pass must retain its own shoulder. Frame counters are
/// vblank ticks, not necessarily one tick per 30 Hz rendered frame.
fn paired(frame: u64, other: u64) -> bool {
    other != u64::MAX && frame.saturating_sub(other) <= 12
}

fn scene_settings(mut v: [f32; WORDS], no_vignette: bool, no_gradient: bool) -> [f32; WORDS] {
    if no_vignette {
        if v[0] < 0.0 {
            // The vignette branch also checks rdx_flags. With grading off,
            // mode 0 and neutral parameters take the ungraded scene branch.
            // PQ still sees the original off setting and retains its shoulder.
            v = DEFAULTS;
            v[0] = 0.0;
            v[1] = 10000.0;
            v[24] = 0.0;
        }
        v[14] = 0.0;
    }
    // c6.y must agree with the exposure grid even when the grade is disabled.
    v[25] = if no_gradient { 1.0 } else { 0.0 };
    v
}

pub(crate) fn constants(pq: bool) -> [u32; WORDS] {
    let frame = crate::frame::current();
    let (here, other, counter) = if pq {
        (&LAST_PQ, &LAST_SCENE, &ENCODERS)
    } else {
        (&LAST_SCENE, &LAST_PQ, &SCENES)
    };
    let active = crate::hdr::hdr_active() && paired(frame, other.load(Relaxed));
    if pq || active {
        here.store(frame, Relaxed);
    }
    let display = crate::hdr::display_info().map_or(1000.0, |l| l[1]);
    let options = if pq {
        values()
    } else {
        let effects = crate::shader_cache::postfx_asked();
        scene_settings(values(), effects.vignette, effects.gradient)
    };
    let words = pack(options, display, larp_shader::emit::heap_view_slot(), active);
    let count = counter.fetch_add(1, Relaxed) + 1;
    if matches!(count, 1 | 10 | 120) || count.is_multiple_of(1800) {
        tracing::info!(
            pass = if pq { "PQ" } else { "scene" }, count, frame,
            mapper = f32::from_bits(words[0]), peak_nits = f32::from_bits(words[1]),
            scene_nits = f32::from_bits(words[2]), hud_nits = crate::hdr::paper_white(),
            enabled = words[15] != 0, remove_gradient = words[25] != 0, heap = words[3], "HDR native draw (b13 space50)"
        );
    }
    words
}

pub fn status() -> String {
    if !crate::hdr::hdr_active() {
        return crate::hdr::status();
    }
    if !READY.load(Relaxed) {
        return "HDR10 active. Native tone mapping unavailable.".into();
    }
    let v = values();
    if v[0] < 0.0 {
        return "Game HDR10. No extra tone mapping.".into();
    }
    let frame = crate::frame::current();
    if !paired(frame, LAST_SCENE.load(Relaxed)) || !paired(frame, LAST_PQ.load(Relaxed)) {
        return "HDR10 active. Waiting for the scene and PQ passes.".into();
    }
    let name = ["Game", "RenoDRT", "ACES", "DICE", "Reinhard", "RenoDX", "PsychoV-22"][v[0] as usize];
    let peak = if v[1] > 0.0 { v[1] } else { crate::hdr::display_info().map_or(1000.0, |d| d[1]) };
    format!("{name}, peak {peak:.0}, scene {:.0}, HUD {:.0} nits.", v[2].min(peak), crate::hdr::paper_white())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gradient_switch_is_scene_only_and_independent_of_pq_pairing() {
        for mapper in [-1.0, 5.0, 6.0] {
            let mut v = DEFAULTS;
            v[0] = mapper;
            for vignette in [false, true] {
                for paired in [false, true] {
                    let base = pack(scene_settings(v, vignette, false), 750.0, 42, paired);
                    let mut on = pack(scene_settings(v, vignette, true), 750.0, 42, paired);
                    assert_eq!(on[25], 1.0f32.to_bits());
                    assert_eq!(base[25], 0);
                    on[25] = 0;
                    assert_eq!(on, base);
                    assert_eq!(pack(v, 750.0, 42, paired)[25], 0);
                }
            }
        }
        assert_eq!(bounded(25, 1.0), None);
    }

    #[test]
    fn no_vignette_keeps_hdr_grading_and_vanilla_shoulder_independent() {
        let mut v = DEFAULTS;
        v[0] = 5.0;
        v[1] = 750.0;
        v[4] = 1.12;
        let mut changed = scene_settings(v, true, false);
        assert_eq!(changed[14], 0.0);
        changed[14] = v[14];
        assert_eq!(changed, v);
        v[0] = -1.0;
        let neutral = pack(scene_settings(v, true, false), 750.0, 123, true);
        assert_eq!((neutral[0], neutral[14], neutral[15]), (0, 0, 1.0f32.to_bits()));
        assert_eq!(neutral[4], 1.0f32.to_bits());
        assert_eq!(neutral[2], 203f32.to_bits());
        assert_eq!(pack(scene_settings(v, false, false), 750.0, 123, true)[15], 0);
        assert_eq!(pack(scene_settings(v, true, false), 750.0, 123, false)[15], 0);
    }

    #[test]
    fn c1_packet_matches_b13_and_does_not_grade_fallback_output() {
        let mut v = DEFAULTS;
        v[1] = 750.0;
        for mode in [5.0, 6.0] {
            v[0] = mode;
            let w = pack(v, 1200.0, 606_783, true);
            assert_eq!(&w[..4], &[mode.to_bits(), 750f32.to_bits(), 203f32.to_bits(), 606_783]);
            for k in [15, 23, 24] { assert_eq!(w[k], 1.0f32.to_bits()); }
            let bypass = pack(v, 1200.0, 123, false);
            assert_eq!((bypass[3], bypass[15], bypass[24]), (123, 0, 0));
        }
        let off = pack(DEFAULTS, 800.0, 123, true);
        assert_eq!((off[1], off[15], off[24]), (800f32.to_bits(), 0, 0));
        assert_eq!(bounded(0, 10.0), None);
        assert_eq!(bounded(3, 0.0), None);
        assert_eq!(bounded(15, 1.0), None);
        assert_eq!(bounded(1, f32::NAN), None);
        assert!(!paired(90, u64::MAX));
        assert!(!paired(90, 20));
        assert!(paired(90, 85));
    }
}
