//! Read-only timing hint for a scanner caption. Phone and scanner share this
//! bus, so a mod must still find a real, playing scanner phrase on its own.
use super::{PAD_JACKS, USB_PLAYING, is_streaming, radio_on};
use std::sync::atomic::{AtomicU64, Ordering};
use windows_sys::Win32::System::SystemInformation::GetTickCount64;

static LAST_BLOCK_MS: AtomicU64 = AtomicU64::new(0);

fn live() -> bool {
    radio_on()
        && is_streaming()
        && USB_PLAYING.load(Ordering::Acquire)
        && PAD_JACKS.load(Ordering::Acquire) == 0
}

fn audible(mixed: &[f32], channels: usize) -> bool {
    // USB output path 3 drives the mono speaker from channel 2. Ignore
    // actuator channels 3/4, sub -60 dBFS noise and isolated clicks.
    channels >= 4
        && mixed
            .chunks_exact(channels)
            .filter(|frame| frame[1].is_finite() && frame[1].abs() >= 0.001)
            .nth(3)
            .is_some()
}

pub(super) fn submitted(mixed: &[f32], channels: usize) {
    if live() && audible(mixed, channels) {
        // SAFETY: monotonic Windows uptime, no arguments or process state.
        LAST_BLOCK_MS.store(unsafe { GetTickCount64() }, Ordering::Release);
    }
}

pub(super) fn reset() {
    LAST_BLOCK_MS.store(0, Ordering::Release);
}

fn age(now: u64, last: u64) -> u32 {
    if last == 0 {
        return u32::MAX;
    }
    u32::try_from(now.saturating_sub(last)).unwrap_or(u32::MAX)
}

/// Time since the last accepted speaker block, or MAX for no evidence.
pub fn pad_radio_age_ms() -> u32 {
    if !live() {
        return u32::MAX;
    }
    let last = LAST_BLOCK_MS.load(Ordering::Acquire);
    // SAFETY: as in submitted().
    age(unsafe { GetTickCount64() }, last)
}

#[cfg(test)]
mod tests {
    use super::super::{
        ACTIVE, PAD_GROUP, PLAYING, PadRoute, RADIO, SPEAKER, STREAMING, tests::ROUTE_STATE,
    };
    use super::*;

    #[test]
    fn speaker_only_after_gain_excludes_grip_silence_and_clicks() {
        let mut frames = [0.8, 0.0, 1.0, -1.0].repeat(32);
        assert!(!audible(&frames, 4));
        frames[1] = 0.2;
        frames[5] = f32::NAN;
        frames[9] = f32::INFINITY;
        frames[13] = 0.0009;
        assert!(!audible(&frames, 4));
        assert!(!audible(&frames, 0));
        assert!(!audible(&frames, 2));
        assert!(audible(&[0.0, -0.01, 0.0, 0.0].repeat(4), 4));
    }

    #[test]
    fn age_is_monotonic_and_never_wraps_back_to_recent() {
        assert_eq!(age(12, 0), u32::MAX);
        assert_eq!(age(5080, 4960), 120);
        assert_eq!(age(u64::MAX, 100), u32::MAX);
    }

    #[test]
    fn requires_current_wired_speaker_and_enabled_police_routing() {
        let _guard = ROUTE_STATE.lock().unwrap_or_else(|e| e.into_inner());
        let flags = [
            &RADIO,
            &SPEAKER,
            &ACTIVE,
            &PLAYING,
            &USB_PLAYING,
            &STREAMING,
        ];
        let old = flags.map(|f| f.swap(true, Ordering::AcqRel));
        let group = PAD_GROUP.swap(0x1000, Ordering::AcqRel);
        let mut route = PadRoute::default();
        let samples = [0.0, 0.2, 0.0, 0.0].repeat(4);
        route.confirm_path(true, false);
        assert_eq!(pad_radio_age_ms(), u32::MAX);
        submitted(&samples, 4);
        assert!(pad_radio_age_ms() < 1000);
        route.confirm_path(true, true);
        submitted(&samples, 4);
        assert_eq!(pad_radio_age_ms(), u32::MAX);
        route.confirm_path(true, false);
        assert_eq!(pad_radio_age_ms(), u32::MAX);
        for flag in flags {
            flag.store(false, Ordering::Release);
            submitted(&samples, 4);
            assert_eq!(pad_radio_age_ms(), u32::MAX);
            flag.store(true, Ordering::Release);
            assert_eq!(pad_radio_age_ms(), u32::MAX);
        }
        submitted(&samples, 4);
        drop(route);
        assert_eq!(pad_radio_age_ms(), u32::MAX);
        PAD_GROUP.store(group, Ordering::Release);
        for (flag, value) in flags.into_iter().zip(old) {
            flag.store(value, Ordering::Release);
        }
    }
}
