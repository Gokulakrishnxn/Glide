//! Tauri application crate: a thin IPC adapter over `glide-core`.

mod commands;
mod state;

use state::AppState;

pub fn run() {
    tauri::Builder::default()
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            commands::pty::pty_spawn,
            commands::pty::pty_write,
            commands::pty::pty_run_command,
            commands::pty::pty_resize,
            commands::pty::pty_kill,
            commands::agents::agent_usage,
            commands::agents::agent_usage_release,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Glide");
}
