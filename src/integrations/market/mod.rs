//! Shared market collector. Only background workers enter the network paths.
mod cache;
mod naver;
mod parser;
#[cfg(test)]
mod tests;

use crate::features::market::{movers, MarketView, Quote, Settings, Snapshot, VIEWS};
use serde_json::Value;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::Instant,
};

type CachedQuotes = Option<(Instant, Settings, Vec<Quote>)>;
#[derive(Default)]
pub struct Market {
    cache: [Mutex<CachedQuotes>; VIEWS.len()],
    industries: cache::IndustryCache,
    enabled: AtomicBool,
}

impl Market {
    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.store(enabled, Ordering::Release);
    }

    pub fn sectors(&self) -> Value {
        if !self.enabled.load(Ordering::Acquire) {
            return cache::empty("disabled");
        }
        let client = naver::client();
        let result = self.industries.load(|| {
            naver::industries(&|path| {
                self.enabled
                    .load(Ordering::Acquire)
                    .then(|| client(path))
                    .flatten()
            })
        });
        if self.enabled.load(Ordering::Acquire) {
            result.response()
        } else {
            cache::empty("disabled")
        }
    }

    pub fn refresh(&self, view: usize, cfg: &Value) -> Snapshot {
        let client = naver::client();
        self.fetch(view, cfg, &|path| {
            self.enabled
                .load(Ordering::Acquire)
                .then(|| client(path))
                .flatten()
        })
    }

    fn fetch(&self, view: usize, cfg: &Value, get: &naver::Get) -> Snapshot {
        let settings = Settings::read(cfg);
        if !settings.enabled {
            return Snapshot::default();
        }
        let (indices, groups, mut quotes) = std::thread::scope(|s| {
            let wide = s.spawn(|| naver::indices(get));
            let sectors = s.spawn(|| self.industries.load(|| naver::industries(get)));
            let quotes = if matches!(VIEWS[view], MarketView::Movers | MarketView::Sectors) {
                None
            } else {
                self.cached(view, &settings, get)
            };
            (wide.join().unwrap(), sectors.join().unwrap(), quotes)
        });
        let mut breadth = (0, 0);
        if let Some(data) = groups.data {
            breadth = data.breadth;
            if VIEWS[view] == MarketView::Movers {
                quotes = Some(movers(&data.rows, settings.movers_count));
            }
            if VIEWS[view] == MarketView::Sectors {
                quotes = Some(
                    settings
                        .sectors
                        .iter()
                        .map(|name| {
                            data.rows
                                .iter()
                                .find(|q| q.name == *name)
                                .cloned()
                                .unwrap_or_else(|| Quote {
                                    name: name.clone(),
                                    price: if data.complete && !groups.stale {
                                        "없는 업종"
                                    } else {
                                        "조회 실패"
                                    }
                                    .into(),
                                    unavailable: true,
                                    ..Default::default()
                                })
                        })
                        .collect(),
                );
            }
        } else if VIEWS[view] == MarketView::Sectors && settings.sectors.is_empty() {
            quotes = Some(vec![])
        }
        Snapshot {
            indices,
            breadth,
            failed: quotes.is_none(),
            quotes,
        }
    }

    fn cached(&self, view: usize, settings: &Settings, get: &naver::Get) -> Option<Vec<Quote>> {
        let old = self.cache[view]
            .lock()
            .unwrap()
            .clone()
            .filter(|(_, cfg, _)| !cfg.changed(settings, view));
        if let Some((time, _, rows)) = &old {
            if time.elapsed() < cache::TTL {
                return Some(rows.clone());
            }
        }
        if let Some(rows) = naver::quotes(view, settings, get) {
            *self.cache[view].lock().unwrap() =
                Some((Instant::now(), settings.clone(), rows.clone()));
            Some(rows)
        } else {
            old.map(|(_, _, rows)| rows)
        }
    }
}
