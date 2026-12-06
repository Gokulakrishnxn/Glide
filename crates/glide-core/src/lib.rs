//! Glide core: everything the terminal needs that does not depend on Tauri.
//!
//! Kept free of UI and IPC concerns so it can be unit-tested quickly with
//! `cargo test -p glide-core`. See `docs/ARCHITECTURE.md`.

pub mod blocks;
pub mod agent_usage;
pub mod events;
pub mod osc;
pub mod pty;
pub mod shell;
pub mod utf8;

pub use events::SessionEvent;
