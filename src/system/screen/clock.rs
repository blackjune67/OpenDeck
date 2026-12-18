//! Device clock sampling and the stable, minute-level dashboard preview.
use super::{presentation, App, Arc, Output, Rate, Tiles, Wide};

use std::time::{Duration, Instant};

const AFTER_NAVIGATION: Duration = Duration::from_millis(350);

#[derive(Default)]
pub(super) struct Policy {
    pub(super) held: bool,
    resume_at: Option<Instant>,
}

impl Policy {
    pub(super) fn arrived(&mut self, now: Instant) {
        self.resume_at = Some(now + AFTER_NAVIGATION);
    }

    fn permits(&self, now: Instant) -> bool {
        !self.held && self.resume_at.is_none_or(|at| now >= at)
    }
}

pub(super) fn preview(app: &App, now: chrono::DateTime<chrono::Utc>) -> Option<Arc<Wide>> {
    app.clock_visible().then(|| {
        // A settled clock at the start of the minute.
        let minute =
            chrono::DateTime::from_timestamp(now.timestamp().div_euclid(60) * 60, 999_999_999)
                .unwrap_or(now);
        let mut still = presentation::clock::face(app, minute);
        crate::locale::render(&mut Tiles::new(), &mut still, app.en());
        Arc::new(still)
    })
}

impl super::Frame {
    pub(super) fn use_minute_preview(&mut self) {
        if let Some(preview) = &self.clock_preview {
            self.wide = (**preview).clone();
        }
    }
}

impl Output {
    pub(super) fn clock_allowed(&self, now: Instant) -> bool {
        self.partial_enabled && self.pacing.rate != Rate::Paused && self.clock.permits(now)
    }

    pub fn animate_clock(&mut self, app: &App, wall: chrono::DateTime<chrono::Utc>, now: Instant) {
        if !self.clock_allowed(now) || self.navigating() || self.probe_at.is_some() {
            return;
        }
        let Some(frame) = &self.wanted else {
            return;
        };
        if frame.page != app.nav().page || frame.view.as_ref() != app.view() || !app.clock_visible()
        {
            return;
        }
        if let Some(animation) = presentation::clock::gif(app) {
            self.advance_gif(animation, now);
            return;
        }
        self.gif_timer = None;
        let Some(frame) = &mut self.wanted else {
            return;
        };
        let mut wide = presentation::clock::face(app, wall);
        crate::locale::render(&mut Tiles::new(), &mut wide, frame.en);
        if wide != frame.wide {
            Arc::make_mut(frame).wide = wide;
        }
    }
}
