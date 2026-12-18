//! Device clock sampling and the stable, minute-level dashboard preview.
use super::{presentation, App, Arc, Output, Page, Rate, Tiles, Wide};

pub(super) fn in_folder(app: &App) -> bool {
    app.nav().page == Page::Home && !app.nav().folder_path.is_empty()
}

pub(super) fn preview(
    app: &App,
    now: chrono::DateTime<chrono::Utc>,
    wide: &mut Wide,
) -> Option<Arc<Wide>> {
    app.clock_visible().then(|| {
        // A settled clock at the start of the minute.
        let minute =
            chrono::DateTime::from_timestamp(now.timestamp().div_euclid(60) * 60, 999_999_999)
                .unwrap_or(now);
        let mut still = presentation::clock::face(app, minute);
        crate::locale::render(&mut Tiles::new(), &mut still, app.en());
        if in_folder(app) {
            *wide = still.clone();
        }
        Arc::new(still)
    })
}

impl super::Frame {
    pub(super) fn settle_clock(&mut self) {
        if let Some(preview) = &self.clock_preview {
            self.wide = (**preview).clone();
        }
    }
}

impl Output {
    pub fn animate_clock(&mut self, app: &App, wall: chrono::DateTime<chrono::Utc>) {
        if !self.partial_enabled || self.pacing.rate == Rate::Paused || in_folder(app) {
            return;
        }
        let Some(frame) = &mut self.wanted else {
            return;
        };
        if frame.page != app.nav().page || frame.view.as_ref() != app.view() || !app.clock_visible()
        {
            return;
        }
        let mut wide = presentation::clock::face(app, wall);
        crate::locale::render(&mut Tiles::new(), &mut wide, frame.en);
        if wide != frame.wide {
            Arc::make_mut(frame).wide = wide;
        }
    }
}
