//! Profile media folders (the wide-key GIF), shared by the web thread and the runtime.
use crate::dashboard::application::ports::ProfileMedia;
use crate::integrations::wide_gif::store::Store;
use std::{collections::HashMap, sync::Mutex};

/// Where GIFs are kept, and per profile a count of changes so the runtime reloads only a
/// replaced file. Without a store (tests that need none) nothing is read or written.
#[derive(Debug, Default)]
pub struct MediaFiles {
    store: Option<Store>,
    generations: Mutex<HashMap<String, u64>>,
}

impl MediaFiles {
    pub fn new(store: Store) -> Self {
        Self {
            store: Some(store),
            generations: Mutex::default(),
        }
    }

    pub fn store(&self) -> Option<&Store> {
        self.store.as_ref()
    }

    /// Changes whenever the dashboard replaces, copies over or removes this profile's files.
    pub fn generation(&self, id: &str) -> u64 {
        let generations = self.generations.lock().unwrap_or_else(|e| e.into_inner());
        generations.get(id).copied().unwrap_or(0)
    }

    pub(crate) fn replaced(&self, id: &str) {
        let mut generations = self.generations.lock().unwrap_or_else(|e| e.into_inner());
        *generations.entry(id.to_owned()).or_default() += 1;
    }
}

/// The use cases' view of the folders.
pub struct Folders<'a>(pub &'a MediaFiles);

impl ProfileMedia for Folders<'_> {
    fn copy(&mut self, from: &str, to: &str) -> Result<(), String> {
        let Some(store) = self.0.store() else {
            return Ok(());
        };
        store.copy(from, to).map_err(|err| err.to_string())?;
        self.0.replaced(to);
        Ok(())
    }

    fn remove(&mut self, id: &str) -> Result<(), String> {
        let Some(store) = self.0.store() else {
            return Ok(());
        };
        store.remove(id).map_err(|err| err.to_string())?;
        self.0.replaced(id);
        Ok(())
    }
}
