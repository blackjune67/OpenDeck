use crate::features::market::Quote;
use serde_json::{json, Value};
use std::{
    sync::{Arc, Condvar, Mutex},
    time::{Duration, Instant},
};

pub(super) const TTL: Duration = Duration::from_secs(60);

pub(super) struct Industries {
    pub rows: Vec<Quote>,
    pub breadth: (i64, i64),
    pub complete: bool,
}

struct Entry {
    data: Arc<Industries>,
    fetched: Instant,
    updated_at: String,
}

#[derive(Default)]
struct State {
    fetching: bool,
    last: Option<Entry>,
    stale: bool,
}

#[derive(Default)]
pub(super) struct IndustryCache {
    state: Mutex<State>,
    ready: Condvar,
}

#[derive(Clone)]
pub(super) struct ResultSet {
    pub data: Option<Arc<Industries>>,
    updated_at: Option<String>,
    pub stale: bool,
}

impl ResultSet {
    pub fn response(&self) -> Value {
        let Some(data) = &self.data else {
            return empty("unavailable");
        };
        json!({"state":if self.stale {"stale"}else{"fresh"},
            "complete":data.complete && !self.stale,
            "names":data.rows.iter().map(|q|&q.name).collect::<Vec<_>>(),
            "updated_at":self.updated_at})
    }
}

pub(super) fn empty(state: &str) -> Value {
    json!({"state":state,"complete":false,"names":[],"updated_at":null})
}

impl IndustryCache {
    /// Called only by HTTP and collector workers. Release the lock for the entire request.
    pub fn load(&self, fetch: impl FnOnce() -> Option<Industries>) -> ResultSet {
        let mut state = self.state.lock().unwrap();
        if state.fetching {
            state = self.ready.wait_while(state, |s| s.fetching).unwrap();
        } else if state
            .last
            .as_ref()
            .is_none_or(|e| e.fetched.elapsed() >= TTL)
        {
            state.fetching = true;
            drop(state);
            let result = fetch();
            state = self.state.lock().unwrap();
            state.stale = result.is_none();
            if let Some(data) = result {
                state.last = Some(Entry {
                    data: Arc::new(data),
                    fetched: Instant::now(),
                    updated_at: chrono::Utc::now()
                        .to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
                });
            }
            state.fetching = false;
            self.ready.notify_all();
        }
        ResultSet {
            data: state.last.as_ref().map(|e| e.data.clone()),
            updated_at: state.last.as_ref().map(|e| e.updated_at.clone()),
            stale: state.stale,
        }
    }

    #[cfg(test)]
    pub(super) fn expire(&self) {
        self.state.lock().unwrap().last.as_mut().unwrap().fetched = Instant::now() - TTL;
    }
}
