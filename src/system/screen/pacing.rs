//! Adaptive pacing for optional clock updates on one HID connection.
use crate::deck::{TransferTime, SLOW_WRITE};
use std::time::{Duration, Instant};

const STALLED: Duration = Duration::from_millis(500);
const FAST: Duration = Duration::from_millis(50);
const HEALTHY_FRAMES: u8 = 5;
const HEALTHY_PROBES: u8 = 2;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Rate {
    #[default]
    Normal,
    Five,
    One,
    Paused,
}

impl Rate {
    fn slower(self) -> Self {
        match self {
            Self::Normal => Self::Five,
            Self::Five => Self::One,
            Self::One | Self::Paused => Self::Paused,
        }
    }

    fn faster(self) -> Self {
        match self {
            Self::Paused => Self::One,
            Self::One => Self::Five,
            Self::Five | Self::Normal => Self::Normal,
        }
    }

    pub(super) fn fps(self) -> i64 {
        match self {
            Self::Normal => crate::presentation::clock::DEVICE_FPS,
            Self::Five => 5,
            Self::One => 1,
            Self::Paused => 0,
        }
    }
}

#[derive(Default)]
pub(super) struct Pacing {
    pub(super) rate: Rate,
    healthy: u8,
    last_animation: Option<Instant>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Transfer {
    Wide,
    FullAnimation,
    Keepalive,
    Other,
}

impl Pacing {
    pub(super) fn started_animation(&mut self, now: Instant) {
        self.last_animation = Some(now);
    }

    pub(super) fn animation_due(&self, now: Instant) -> bool {
        match self.rate {
            // Normal ticks already follow the wall clock.
            Rate::Normal => true,
            Rate::Paused => false,
            rate => self.last_animation.is_none_or(|last| {
                now.duration_since(last) >= Duration::from_secs(1) / rate.fps() as u32
            }),
        }
    }

    // A single responsive keepalive lets real page changes resume before animation.
    pub(super) fn waiting_for_probe(&self) -> bool {
        self.rate == Rate::Paused && self.healthy == 0
    }

    pub(super) fn observe(&mut self, kind: Transfer, timing: TransferTime) {
        // Large manifests naturally take longer than a single animation frame.
        let latency = match kind {
            Transfer::Wide => timing.elapsed,
            _ => timing.longest_write,
        };
        let old = self.rate;
        if latency >= SLOW_WRITE {
            self.healthy = 0;
            self.rate = if latency >= STALLED {
                Rate::Paused
            } else {
                self.rate.slower()
            };
        } else if self.rate != Rate::Normal {
            let required = match (self.rate, kind) {
                (Rate::Paused, Transfer::Keepalive) => HEALTHY_PROBES,
                (Rate::Paused, _) => return,
                (_, Transfer::Wide | Transfer::FullAnimation) => HEALTHY_FRAMES,
                _ => return,
            };
            if kind != Transfer::Keepalive && latency > FAST {
                self.healthy = 0;
                return;
            }
            self.healthy += 1;
            if self.healthy >= required {
                self.healthy = 0;
                self.rate = self.rate.faster();
            }
        }
        if old != self.rate {
            eprintln!(
                "deck: clock animation {} -> {} fps (HID {}ms)",
                old.fps(),
                self.rate.fps(),
                latency.as_millis()
            );
        }
    }

    pub(super) fn failed(&mut self) {
        self.healthy = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn timing(ms: u64) -> TransferTime {
        let elapsed = Duration::from_millis(ms);
        TransferTime {
            elapsed,
            longest_write: elapsed,
        }
    }

    #[test]
    fn successive_delays_limit_dispatch_then_pause_until_two_good_probes() {
        let mut pacing = Pacing::default();
        let now = Instant::now();
        assert_eq!(pacing.rate.fps(), 15);
        for (rate, gap) in [(Rate::Five, 200), (Rate::One, 1000)] {
            pacing.started_animation(now);
            pacing.observe(Transfer::Wide, timing(100));
            assert_eq!(pacing.rate, rate);
            assert!(!pacing.animation_due(now + Duration::from_millis(gap - 1)));
            assert!(pacing.animation_due(now + Duration::from_millis(gap)));
        }
        pacing.observe(Transfer::Wide, timing(125));
        assert!(!pacing.animation_due(now + Duration::from_secs(60)));
        assert!(pacing.waiting_for_probe());
        pacing.observe(Transfer::Keepalive, timing(1));
        assert!(!pacing.waiting_for_probe());
        pacing.observe(Transfer::Other, timing(1));
        assert_eq!(pacing.rate, Rate::Paused);
        pacing.observe(Transfer::Keepalive, timing(986));
        assert!(pacing.waiting_for_probe());
        pacing.observe(Transfer::Keepalive, timing(2));
        pacing.failed();
        pacing.observe(Transfer::Keepalive, timing(2));
        assert_eq!(pacing.rate, Rate::Paused);
        pacing.observe(Transfer::Keepalive, timing(2));
        assert_eq!(pacing.rate, Rate::One);
    }

    #[test]
    fn recovery_requires_consecutive_fast_animations_at_each_rate() {
        let mut pacing = Pacing::default();
        pacing.observe(Transfer::Wide, timing(120));
        pacing.observe(Transfer::Other, timing(110));
        for (before, after) in [(Rate::One, Rate::Five), (Rate::Five, Rate::Normal)] {
            for _ in 0..4 {
                pacing.observe(Transfer::Wide, timing(25));
            }
            pacing.observe(Transfer::Wide, timing(70));
            for _ in 0..4 {
                pacing.observe(Transfer::Wide, timing(25));
                pacing.observe(Transfer::Keepalive, timing(1));
            }
            assert_eq!(pacing.rate, before);
            pacing.observe(Transfer::Wide, timing(25));
            assert_eq!(pacing.rate, after);
        }
    }

    #[test]
    fn only_wide_transfers_use_the_whole_frame_as_a_latency_sample() {
        let mut pacing = Pacing::default();
        let large = TransferTime {
            elapsed: STALLED,
            longest_write: Duration::from_millis(3),
        };
        pacing.observe(Transfer::Other, large);
        pacing.observe(Transfer::FullAnimation, large);
        assert_eq!(pacing.rate, Rate::Normal);
        pacing.observe(Transfer::Wide, large);
        assert_eq!(pacing.rate, Rate::Paused);
        for kind in [
            Transfer::Other,
            Transfer::Keepalive,
            Transfer::FullAnimation,
        ] {
            let mut pacing = Pacing::default();
            pacing.observe(kind, timing(1000));
            assert!(pacing.waiting_for_probe());
        }
    }
}
