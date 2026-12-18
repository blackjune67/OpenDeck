use super::{Arc, Frame, Icons, Renderer, Result, Tiles};
use std::collections::VecDeque;

/// Keep the two most recent layouts so Up can reuse the parent's key images.
/// Always redraw the wide key and send the complete manifest on navigation.
#[derive(Default)]
pub(super) struct KeyCache(VecDeque<(Arc<Tiles>, Icons)>);

impl KeyCache {
    pub(super) fn contains(&self, frame: &Frame) -> bool {
        self.0.iter().any(|(tiles, _)| *tiles == frame.tiles)
    }

    pub(super) fn render(&mut self, renderer: &Renderer, frame: &Frame) -> Result<Icons> {
        if let Some(index) = self.0.iter().position(|(tiles, _)| *tiles == frame.tiles) {
            self.0.swap(0, index);
            let mut rendered = self.0[0].1.clone();
            rendered.insert(13, renderer.wide(&frame.wide)?);
            return Ok(rendered);
        }
        let icons = renderer.icons(&frame.tiles, &frame.wide)?;
        let mut keys = icons.clone();
        keys.remove(&13);
        self.0.truncate(1);
        self.0.push_front((frame.tiles.clone(), keys));
        Ok(icons)
    }
}
