//! At 30 Hz with DLSS 3x, resuming from a menu can leave the simulation
//! three real frames ahead while the driver's sleep returns immediately.
//! Move part of the blocked time from *after* sampling input to before it.
//! Leave the title clock, Reflex markers and the presentation thread alone.

use std::cell::Cell;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
struct History {
    frame: u64,
    at: Option<Instant>,
    stable: u8,
}

impl History {
    const EMPTY: Self = Self {
        frame: 0,
        at: None,
        stable: 0,
    };

    fn present(&mut self, frame: u64, now: Instant) {
        let consecutive = frame.checked_sub(self.frame) == Some(1)
            && self.at.is_some_and(|at| {
                (30_500..=36_100).contains(&now.saturating_duration_since(at).as_micros())
            });
        self.stable = if consecutive {
            self.stable.saturating_add(1)
        } else {
            0
        };
        self.frame = frame;
        self.at = Some(now);
    }

    fn delay_us(
        &self,
        frame: u64,
        now: Instant,
        previous: Option<Instant>,
        interval: u64,
        driver_us: u64,
    ) -> u64 {
        let (Some(at), Some(previous)) = (self.at, previous) else {
            return 0;
        };
        if frame.checked_sub(self.frame) != Some(3)
            || self.stable < 4
            || driver_us >= 1_600
            || !(33_000..=33_660).contains(&interval)
            || now < at
            || now < previous
        {
            return 0;
        }
        let age = now.duration_since(at).as_micros();
        let elapsed = now.duration_since(previous).as_micros();
        if age >= 28_000 || elapsed >= 36_000 {
            return 0;
        }
        // Aim for ~1 2/3 intervals of pipeline depth at 30 Hz. More aggressive
        // settings made simulation intervals less consistent on a 4090.
        // Approach it gradually: never request a gap over 36 ms between ticks.
        let until = (3 * interval).saturating_sub(55_500 + age as u64);
        let wait = until.min(23_000).min(36_000 - elapsed as u64);
        if wait < 800 { 0 } else { wait }
    }
}

static HISTORY: Mutex<History> = Mutex::new(History::EMPTY);

thread_local! {
    static PREVIOUS: Cell<Option<Instant>> = const { Cell::new(None) };
}

fn eligible() -> bool {
    crate::dlssfg::steady_triple() && !crate::framewarp::active()
}

pub(super) fn presented(frame: u64) {
    if frame != 0
        && eligible()
        && let Ok(mut state) = HISTORY.try_lock()
    {
        state.present(frame, Instant::now());
    }
}

pub(super) fn before_input(frame: u64, driver_us: u64) {
    if !eligible() {
        PREVIOUS.set(None);
        return;
    }
    let now = Instant::now();
    let previous = PREVIOUS.replace(Some(now));
    if driver_us >= 1_600 {
        return;
    }
    // No wait while holding a lock. A racing present, stale marker or newly
    // active mode simply skips a correction. Never wait on a GPU fence here.
    let snapshot = match HISTORY.try_lock() {
        Ok(history) => *history,
        Err(_) => return,
    };
    let Some(interval) = crate::frame::try_interval_us() else {
        return;
    };
    let us = snapshot.delay_us(frame, now, previous, interval, driver_us);
    if us != 0 {
        std::thread::sleep(Duration::from_micros(us));
        PREVIOUS.set(Some(Instant::now()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ready() -> (History, Instant) {
        let mut h = History::EMPTY;
        let start = Instant::now();
        for i in 0..5 {
            h.present(80 + i, start + Duration::from_micros(i * 33_333));
        }
        (h, h.at.unwrap())
    }

    #[test]
    fn only_three_queued_frames_with_a_short_driver_sleep() {
        let (h, t) = ready();
        let now = t + Duration::from_millis(4);
        let prev = Some(now - Duration::from_millis(11));
        assert_eq!(h.delay_us(87, now, prev, 33_333, 30), 23_000);
        for frame in [0, 83, 84, 85, 86, 88, u64::MAX] {
            assert_eq!(h.delay_us(frame, now, prev, 33_333, 30), 0);
        }
        for rate in [0, 8_333, 16_667, 25_000, 41_667, u64::MAX] {
            assert_eq!(h.delay_us(87, now, prev, rate, 30), 0);
        }
        assert_eq!(h.delay_us(87, now, prev, 33_333, 1_600), 0);
        assert_eq!(h.delay_us(87, now, None, 33_333, 0), 0);
    }

    #[test]
    fn caps_the_first_shift_and_ignores_late_updates() {
        let (h, t) = ready();
        let now = t + Duration::from_millis(4);
        for elapsed in [
            0, 8_000, 13_000, 18_000, 32_000, 33_300, 35_200, 35_500, 36_000, 75_000,
        ] {
            let prev = Some(now - Duration::from_micros(elapsed));
            let wait = h.delay_us(87, now, prev, 33_333, 15);
            assert!(wait <= 23_000 && wait <= 36_000u64.saturating_sub(elapsed));
            if elapsed > 35_200 {
                assert_eq!(wait, 0);
            }
        }
        let prev = Some(now - Duration::from_micros(33_000));
        assert_eq!(h.delay_us(87, now, prev, 33_333, 10), 3_000);
        assert_eq!(
            h.delay_us(87, now, Some(now + Duration::from_secs(1)), 33_333, 10),
            0
        );
    }

    #[test]
    fn breaks_history_on_a_missed_present_or_stall() {
        let (mut h, t) = ready();
        let later = t + Duration::from_millis(29);
        assert_eq!(h.delay_us(87, later, Some(t), 33_333, 10), 0);
        h.present(86, t + Duration::from_millis(33));
        assert_eq!(h.stable, 0);
        h.present(87, t + Duration::from_millis(66));
        assert_eq!(h.stable, 1);
        h.present(88, t + Duration::from_millis(133));
        assert_eq!(h.stable, 0);
        assert_eq!(
            h.delay_us(91, t + Duration::from_millis(138), h.at, 33_333, 10),
            0
        );
    }
}
