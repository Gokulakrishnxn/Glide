//! Shared application state handed to every Tauri command.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use glide_core::pty::PtySession;

pub type SessionId = u32;

#[derive(Default)]
pub struct AppState {
    next_id: AtomicU32,
    pub sessions: Mutex<HashMap<SessionId, Arc<PtySession>>>,
}

impl AppState {
    pub fn allocate_id(&self) -> SessionId {
        self.next_id.fetch_add(1, Ordering::Relaxed) + 1
    }

    pub fn session(&self, id: SessionId) -> Result<Arc<PtySession>, String> {
        self.sessions
            .lock()
            .unwrap()
            .get(&id)
            .cloned()
            .ok_or_else(|| format!("no session {id}"))
    }
}
