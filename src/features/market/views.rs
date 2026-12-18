use super::{MarketView, Quote, Settings, VIEWS};

impl Settings {
    pub fn current(&self, last: Option<usize>) -> usize {
        last.filter(|id| self.views.contains(id))
            .unwrap_or(self.views[0])
    }
    /// Previous and next feed IDs in the user's rotation, wrapping at both ends.
    pub fn neighbors(&self, view: usize) -> Option<(usize, usize)> {
        let len = self.views.len();
        if !self.enabled || len < 2 {
            return None;
        }
        let Some(index) = self.views.iter().position(|&v| v == view) else {
            // CLI snapshots can explicitly select a view outside the rotation.
            return Some((self.views[len - 1], self.views[0]));
        };
        Some((
            self.views[(index + len - 1) % len],
            self.views[(index + 1) % len],
        ))
    }
}

pub fn movers(rows: &[Quote], count: usize) -> Vec<Quote> {
    let mut ranked: Vec<_> = rows
        .iter()
        .filter(|q| q.change.is_some_and(f64::is_finite))
        .cloned()
        .collect();
    ranked.sort_by(|a, b| b.change.partial_cmp(&a.change).unwrap());
    if ranked.len() > 2 * count {
        ranked.drain(count..ranked.len() - count);
    }
    ranked
}

/// Keep each side of the movers list on its own row, even for short samples.
pub fn slots(view: usize, quotes: &[Quote], count: usize) -> impl Iterator<Item = (usize, &Quote)> {
    let two_rows = VIEWS[view] == MarketView::Movers;
    let limit = if two_rows { 2 * count } else { 10 };
    quotes.iter().take(limit).enumerate().map(move |(i, q)| {
        let slot = if two_rows && i >= count {
            5 + i - count
        } else {
            i
        };
        (slot, q)
    })
}
