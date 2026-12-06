//! PTY commands. Output goes to the UI through a per-session `Channel`, which
//! is ordered and cheaper than global events (see docs/ARCHITECTURE.md §4).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use glide_core::blocks::BlockTracker;
use glide_core::osc::OscParser;
use glide_core::pty::{PtyConfig, PtySession};
use glide_core::{shell, SessionEvent};
use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};

use crate::state::{AppState, Session, SessionId};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpawnOptions {
    pub shell: Option<String>,
    pub cwd: Option<String>,
    pub cols: u16,
    pub rows: u16,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpawnInfo {
    pub session_id: SessionId,
    /// Shell integration was installed, so block events are expected.
    pub integration: bool,
}

#[tauri::command]
pub fn pty_spawn(
    app: AppHandle,
    state: State<'_, AppState>,
    opts: SpawnOptions,
    on_event: Channel<SessionEvent>,
) -> Result<SpawnInfo, String> {
    let id = state.allocate_id();
    let mut config = PtyConfig {
        program: opts.shell,
        cwd: opts.cwd.map(PathBuf::from),
        cols: opts.cols,
        rows: opts.rows,
        ..Default::default()
    };
    let integration = shell::install(&mut config).unwrap_or_else(|e| {
        log::warn!("shell integration unavailable: {e}");
        false
    });

    let tracker = Arc::new(Mutex::new(BlockTracker::new()));
    let exited = Arc::new(AtomicBool::new(false));

    let out = on_event.clone();
    let out_tracker = tracker.clone();
    let mut parser = OscParser::new();
    let exit_tracker = tracker.clone();
    let exit_flag = exited.clone();
    let pty = PtySession::spawn(
        config,
        move |bytes| {
            let events = out_tracker.lock().unwrap().feed(parser.feed(bytes));
            for e in events {
                let _ = out.send(e);
            }
        },
        move |code| {
            for e in exit_tracker.lock().unwrap().finish() {
                let _ = on_event.send(e);
            }
            let _ = on_event.send(SessionEvent::Exited { code });
            exit_flag.store(true, Ordering::SeqCst);
            app.state::<AppState>().sessions.lock().unwrap().remove(&id);
        },
    )
    .map_err(|e| e.to_string())?;

    let mut sessions = state.sessions.lock().unwrap();
    // The shell may already have exited (and tried to remove itself) before
    // we got here; don't keep a dead session.
    if !exited.load(Ordering::SeqCst) {
        sessions.insert(id, Session { pty, tracker });
    }
    Ok(SpawnInfo { session_id: id, integration })
}

#[tauri::command]
pub fn pty_write(state: State<'_, AppState>, session_id: SessionId, data: String) -> Result<(), String> {
    state.session(session_id)?.pty.write(data.as_bytes()).map_err(|e| e.to_string())
}

/// Run a command at the prompt. It is sent as a bracketed paste so newlines
/// and tabs in it are taken literally rather than as keys.
#[tauri::command]
pub fn pty_run_command(state: State<'_, AppState>, session_id: SessionId, command: String) -> Result<(), String> {
    let session = state.session(session_id)?;
    session.tracker.lock().unwrap().expect_command(command.clone());
    let data = format!("\x1b[200~{command}\x1b[201~\r");
    session.pty.write(data.as_bytes()).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn pty_resize(state: State<'_, AppState>, session_id: SessionId, cols: u16, rows: u16) -> Result<(), String> {
    state.session(session_id)?.pty.resize(cols, rows).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn pty_kill(state: State<'_, AppState>, session_id: SessionId) -> Result<(), String> {
    if let Some(s) = state.sessions.lock().unwrap().remove(&session_id) {
        s.pty.kill();
    }
    Ok(())
}
