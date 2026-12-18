//! Optional dual actions for display keys. Only a configured key waits for release.
//! Use the normal press state so a view change, toast or disconnect cancels it too.
use super::{input::LONG, App, Binding, Intent, Page};
use crate::{deck::Event, system::controls, util};
use std::time::{Duration, Instant};

impl App {
    pub(crate) fn home_hold(&self, index: u8) -> Option<&str> {
        if self.nav.page != Page::Home {
            return None;
        }
        let id = match index {
            0..=9 => &self.shortcut_page()[usize::from(index)]["long_press"],
            10..=13 => &controls::profile(&self.cfg)["long_press"][format!("btn:{index}")],
            _ => return None,
        };
        id.as_str().filter(|id| !id.is_empty() && *id != "none")
    }

    /// None delegates to the original fast path, including all built-in feature screens.
    pub(super) fn home_press(&mut self, e: Event) -> Option<Vec<Intent>> {
        let hold = controls::action(self.home_hold(e.index)?, false)?;
        if e.action == 1 {
            if e.index == 13 && self.toast().is_some() {
                self.presses.consumed.insert(e.index);
            } else {
                self.presses
                    .pressed
                    .entry(e.index)
                    .or_insert_with(Instant::now);
            }
            return Some(vec![]);
        }
        // A second release must not also fire the tap after a hold.
        let Some(start) = self.presses.pressed.remove(&e.index) else {
            return Some(vec![]);
        };
        Some(if start.elapsed() >= LONG {
            self.run(hold)
        } else {
            match self.display_binding(e.index) {
                Some(Binding::App(app)) => vec![Intent::LaunchApp(util::text(&app["path"]).into())],
                Some(Binding::Action(id)) => {
                    controls::action(id, false).map_or_else(Vec::new, |action| self.run(action))
                }
                None => self.press(e.index, Duration::ZERO),
            }
        })
    }
}

#[cfg(test)]
mod tests;
