//! Events streamed from a session to the UI. Mirrored in `src/ipc/types.ts`.

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum SessionEvent {
    /// Terminal output. `block_id` is `None` in raw mode (no block open).
    Output { block_id: Option<u64>, data: String },
    /// The shell emitted its first shell-integration mark: blocks are on.
    IntegrationDetected,
    /// The shell is waiting for a command.
    PromptReady { cwd: Option<String>, git_branch: Option<String> },
    /// A command began running; its output follows as `Output { block_id }`.
    BlockStarted { block_id: u64, command: String, cwd: Option<String>, started_at: u64 },
    /// The command finished.
    BlockFinished { block_id: u64, exit_code: Option<i32>, duration_ms: u64 },
    /// The program exited; the session is over.
    Exited { code: Option<u32> },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_camel_case() {
        let e = SessionEvent::BlockFinished { block_id: 3, exit_code: Some(1), duration_ms: 20 };
        assert_eq!(
            serde_json::to_string(&e).unwrap(),
            r#"{"type":"blockFinished","blockId":3,"exitCode":1,"durationMs":20}"#
        );
    }
}
