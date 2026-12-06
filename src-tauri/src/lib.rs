//! Tauri application crate: a thin IPC adapter over `glide-core`.

pub fn run() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("error while running Glide");
}
