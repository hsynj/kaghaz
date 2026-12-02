//! Managed Tauri session state for active document tracking and binary media storage.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// Map of `media_id -> (mime_type, raw_bytes)` served by `kaghaz-media://localhost/<media_id>`.
pub type MediaStoreMap = HashMap<String, (String, Vec<u8>)>;

#[derive(Debug, Default)]
struct SessionInner {
    active_path: Option<PathBuf>,
    opened_count: u64,
}

/// Thread-safe Tauri state tracking the active `.docx` path and in-memory binary media store.
#[derive(Debug, Default, Clone)]
pub struct SessionState {
    inner: Arc<Mutex<SessionInner>>,
    pub media_store: Arc<Mutex<MediaStoreMap>>,
    pub pending_open_path: Arc<Mutex<Option<String>>>,
}

impl SessionState {
    /// Records a newly opened or saved `.docx` path (or `None` for a new untitled document).
    pub fn set_active_path(&self, path: Option<PathBuf>) {
        let mut guard = match self.inner.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        if path.is_some() {
            guard.opened_count = guard.opened_count.saturating_add(1);
        }
        guard.active_path = path;
    }

    /// Returns the currently tracked file path, if any.
    pub fn active_path(&self) -> Option<PathBuf> {
        let guard = match self.inner.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.active_path.clone()
    }

    /// Returns the total number of opened/saved sessions recorded in this app run.
    pub fn opened_count(&self) -> u64 {
        let guard = match self.inner.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.opened_count
    }

    /// Clears all stored binary media entries (e.g. when creating a new blank document).
    pub fn clear_media(&self) {
        let mut guard = match self.media_store.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.clear();
    }

    /// Atomically replaces the active document's binary media store.
    pub fn replace_media(&self, entries: MediaStoreMap) {
        let mut guard = match self.media_store.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        *guard = entries;
    }

    /// Retrieves `(mime_type, raw_bytes)` for a `media_id`, if present.
    pub fn get_media(&self, media_id: &str) -> Option<(String, Vec<u8>)> {
        let guard = match self.media_store.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.get(media_id).cloned()
    }

    /// Stores or clears a pending `.docx` path captured from CLI / OS file association at startup.
    pub fn set_pending_open_path(&self, path: Option<String>) {
        let mut guard = match self.pending_open_path.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        *guard = path;
    }

    /// Atomically takes and clears any pending `.docx` path captured at startup.
    pub fn take_pending_open_path(&self) -> Option<String> {
        let mut guard = match self.pending_open_path.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.take()
    }
}
