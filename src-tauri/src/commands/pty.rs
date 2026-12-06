//! PTY commands. Output goes to the UI through a per-session `Channel`, which
//! is ordered and cheaper than global events (see docs/ARCHITECTURE.md §4).

use std::path::PathBuf;

use glide_core::pty::{PtyConfig, PtySession};
use glide_core::utf8::Utf8Decoder;
use glide_core::SessionEvent;
use serde::Deserialize;
use tauri::ipc::Channel;
use tauri::State;

use crate::state::{AppState, SessionId};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpawnOptions {
    pub shell: Option<String>,
    pub cwd: Option<String>,
    pub cols: u16,
    pub rows: u16,
}

#[tauri::command]
pub fn pty_spawn(
    state: State<'_, AppState>,
    opts: SpawnOptions,
    on_event: Channel<SessionEvent>,
) -> Result<SessionId, String> {
    let id = state.allocate_id();
    let config = PtyConfig {
        program: opts.shell,
        cwd: opts.cwd.map(PathBuf::from),
        cols: opts.cols,
        rows: opts.rows,
        ..Default::default()
    };

    let out = on_event.clone();
    let mut decoder = Utf8Decoder::new();
    let session = PtySession::spawn(
        config,
        move |bytes| {
            let data = decoder.decode(bytes);
            if !data.is_empty() {
                let _ = out.send(SessionEvent::Output { block_id: None, data });
            }
        },
        move |code| {
            let _ = on_event.send(SessionEvent::Exited { code });
        },
    )
    .map_err(|e| e.to_string())?;

    state.sessions.lock().unwrap().insert(id, session);
    Ok(id)
}

#[tauri::command]
pub fn pty_write(state: State<'_, AppState>, session_id: SessionId, data: String) -> Result<(), String> {
    state.session(session_id)?.write(data.as_bytes()).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn pty_resize(state: State<'_, AppState>, session_id: SessionId, cols: u16, rows: u16) -> Result<(), String> {
    state.session(session_id)?.resize(cols, rows).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn pty_kill(state: State<'_, AppState>, session_id: SessionId) -> Result<(), String> {
    if let Some(s) = state.sessions.lock().unwrap().remove(&session_id) {
        s.kill();
    }
    Ok(())
}
