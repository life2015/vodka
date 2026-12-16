//! Opt-in split HUD for native 3840x2160 output. Inspired by the scene/UI
//! separation in LARP Frontier's hudless.rs (RC12.8). The game already has
//! a two-plane presenter here, so ask it for both planes at creation time.
//! No draw interception, late full-frame copy, or frame-to-frame HUD cache.
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use windows::Win32::Graphics::Direct3D12::ID3D12Resource;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT;
use windows::core::Interface;

/// Local modes are latched for one process. Changing the title's number of
/// back buffers mid-run would invalidate its memory layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Off,
    Split,
    Alpha,
    Recompose,
}

impl Mode {
    fn parse(value: &str) -> Self {
        match value.trim() {
            "split" => Self::Split,
            "alpha" => Self::Alpha,
            "recompose" => Self::Recompose,
            _ => Self::Off,
        }
    }
}

pub fn requested() -> Mode {
    static REQUESTED: OnceLock<Mode> = OnceLock::new();
    *REQUESTED.get_or_init(|| {
        std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|dir| dir.join("dlss-hud.txt")))
            .and_then(|path| std::fs::read_to_string(path).ok())
            .map_or(Mode::Off, |value| Mode::parse(&value))
    })
}

pub const UHD: (u32, u32) = (3840, 2160);

/// The application reserves space before the HLE writes uiOverlay. Never
/// request extra surfaces if either budget site was unavailable.
static COMMITTED: AtomicBool = AtomicBool::new(false);

pub fn commit_split(ready: bool) {
    COMMITTED.store(ready, Ordering::Release);
}

pub fn split() -> bool {
    COMMITTED.load(Ordering::Acquire)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Layout {
    Original,
    Paired,
    Unpaired,
}

impl Layout {
    fn classify(expected: bool, size: [u32; 2], ui: Option<([u32; 2], bool)>) -> Self {
        if !expected {
            Self::Original
        } else if (size[0], size[1]) == UHD && ui == Some((size, true)) {
            Self::Paired
        } else {
            Self::Unpaired
        }
    }

    pub(crate) fn can_warp(self) -> bool {
        self != Self::Unpaired
    }

    pub(crate) fn changed(self, previous: Option<Self>) -> bool {
        previous.is_some_and(|p| p != self)
    }
}

/// Owned by exactly one host present. A resize, a skipped evaluation or a
/// generator change cannot make a previous frame's warped scene reappear.
pub(crate) struct Frame {
    pub layout: Layout,
    pub warped: Option<ID3D12Resource>,
    // Some(empty) is an explicit snapshot with no visible F9/F10 panels.
    pub panels: Option<crate::overlay::Batch>,
}

impl Frame {
    pub(crate) fn new(
        scene: &ID3D12Resource,
        size: [u32; 2],
        planes: &[(&crate::resource::HostTexture, DXGI_FORMAT, u32, u32)],
    ) -> Self {
        let ui = match planes {
            [(overlay, _, w, h)] => Some(([*w, *h], overlay.texture.as_raw() != scene.as_raw())),
            _ => None,
        };
        let layout = Layout::classify(split(), size, ui);
        if layout != Layout::Original {
            static SEEN: AtomicU8 = AtomicU8::new(0);
            let bit = if layout == Layout::Paired { 1 } else { 2 };
            if SEEN.load(Ordering::Relaxed) & bit == 0
                && SEEN.fetch_or(bit, Ordering::Relaxed) & bit == 0
            {
                tracing::info!(
                    ?layout,
                    ?size,
                    overlays = planes.len(),
                    ?ui,
                    "DLSS HUD: current presentation planes"
                );
            }
            if !layout.can_warp() && crate::framewarp::active() {
                crate::framewarp::missed_present();
                crate::framewarp::note(crate::framewarp::WarpState::WaitingUi);
            }
        }
        Self {
            layout,
            warped: None,
            panels: None,
        }
    }
}

/// A frame may opt in to recomposition only when its real UI alpha and
/// matching, fully post-processed HUD-less image are both being submitted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct UiInput {
    pub scene_format: u32,
    pub recompose: bool,
}

impl UiInput {
    pub(crate) fn for_frame(
        mode: Mode,
        layout: Layout,
        matched: bool,
        format: DXGI_FORMAT,
    ) -> Option<Self> {
        if layout != Layout::Paired
            || !matched
            || !matches!(mode, Mode::Alpha | Mode::Recompose)
            || format.0 <= 0
        {
            return None;
        }
        Some(Self {
            scene_format: format.0 as u32,
            recompose: mode == Mode::Recompose,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opt_in_is_explicit_and_can_be_disabled_without_rebuilding() {
        assert_eq!(Mode::parse("recompose\r\n"), Mode::Recompose);
        assert_eq!(Mode::parse("alpha"), Mode::Alpha);
        assert_eq!(Mode::parse("split"), Mode::Split);
        for s in ["", "off", "1", "unknown", "recompose\nextra"] {
            assert_eq!(Mode::parse(s), Mode::Off);
        }
    }

    #[test]
    fn recomposition_needs_an_exact_plane_and_a_valid_scene() {
        let format = DXGI_FORMAT(24);
        for layout in [Layout::Original, Layout::Paired, Layout::Unpaired] {
            for mode in [Mode::Off, Mode::Split, Mode::Alpha, Mode::Recompose] {
                assert!(UiInput::for_frame(mode, layout, false, format).is_none());
                assert!(UiInput::for_frame(mode, layout, true, DXGI_FORMAT(0)).is_none());
                let result = UiInput::for_frame(mode, layout, true, format);
                assert_eq!(
                    result.is_some(),
                    layout == Layout::Paired && matches!(mode, Mode::Alpha | Mode::Recompose)
                );
                if let Some(ui) = result {
                    assert_eq!(ui.scene_format, 24);
                    assert_eq!(ui.recompose, mode == Mode::Recompose);
                }
            }
        }
    }

    #[test]
    fn warp_only_sees_a_distinct_matching_scene_for_this_present() {
        let size = [3840, 2160];
        let valid = Some((size, true));
        assert_eq!(Layout::classify(false, size, None), Layout::Original);
        assert!(Layout::Original.can_warp());
        assert_eq!(Layout::classify(true, size, valid), Layout::Paired);
        for input in [None, Some((size, false)), Some(([1920, 1080], true))] {
            let lost = Layout::classify(true, size, input);
            assert!(!lost.can_warp());
            assert!(lost.changed(Some(Layout::Paired)));
            assert!(!lost.changed(Some(lost)));
            let again = Layout::classify(true, size, valid);
            assert!(again.changed(Some(lost)) && again.can_warp());
            assert!(!again.changed(Some(again)));
        }
    }
}
