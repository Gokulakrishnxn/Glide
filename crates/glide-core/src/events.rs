//! Events streamed from a session to the UI. Mirrored in `src/ipc/types.ts`.

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum SessionEvent {
    /// Terminal output. `block_id` is `None` in raw mode (no block open).
    Output { block_id: Option<u64>, data: String },
    /// The program exited; the session is over.
    Exited { code: Option<u32> },
}
