//! Shared application state handed to every Tauri command.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use glide_core::blocks::BlockTracker;
use glide_core::agent_usage::{Agent, UsageReader};
use glide_core::pty::PtySession;

pub type SessionId = u32;

/// A running shell and the tracker that splits its output into blocks.
#[derive(Clone)]
pub struct Session {
    pub pty: Arc<PtySession>,
    pub tracker: Arc<Mutex<BlockTracker>>,
}

#[derive(Default)]
pub struct AppState {
    next_id: AtomicU32,
    pub sessions: Mutex<HashMap<SessionId, Session>>,
    /// Agent session logs being followed, by tab key.
    pub agent_readers: Mutex<HashMap<String, (Agent, UsageReader)>>,
}

impl AppState {
    pub fn allocate_id(&self) -> SessionId {
        self.next_id.fetch_add(1, Ordering::Relaxed) + 1
    }

    pub fn session(&self, id: SessionId) -> Result<Session, String> {
        self.sessions
            .lock()
            .unwrap()
            .get(&id)
            .cloned()
            .ok_or_else(|| format!("no session {id}"))
    }
}
