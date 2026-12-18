//! Profile media folders (the wide-key GIF), shared by the web thread and the runtime.
use crate::dashboard::application::ports::ProfileMedia;
use crate::integrations::wide_gif::store::Store;
use std::sync::atomic::{AtomicU64, Ordering};

/// Where GIFs are kept, and a count of uploads so the runtime reloads a replaced file.
/// Without a store (tests that need none) nothing is read or written.
#[derive(Debug, Default)]
pub struct MediaFiles {
    store: Option<Store>,
    generation: AtomicU64,
}

impl MediaFiles {
    pub fn new(store: Store) -> Self {
        Self {
            store: Some(store),
            generation: AtomicU64::new(0),
        }
    }

    pub fn store(&self) -> Option<&Store> {
        self.store.as_ref()
    }

    /// Changes whenever the dashboard replaces a file.
    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire)
    }

    pub(crate) fn replaced(&self) {
        self.generation.fetch_add(1, Ordering::AcqRel);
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
        self.0.replaced();
        Ok(())
    }

    fn remove(&mut self, id: &str) -> Result<(), String> {
        let Some(store) = self.0.store() else {
            return Ok(());
        };
        store.remove(id).map_err(|err| err.to_string())?;
        self.0.replaced();
        Ok(())
    }
}
