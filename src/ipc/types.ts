// Mirrors glide_core::events::SessionEvent (serde camelCase, tagged by `type`).
export type SessionEvent =
  | { type: "output"; blockId: number | null; data: string }
  | { type: "integrationDetected" }
  | { type: "promptReady"; cwd: string | null; gitBranch: string | null }
  | { type: "blockStarted"; blockId: number; command: string; cwd: string | null; startedAt: number }
  | { type: "blockFinished"; blockId: number; exitCode: number | null; durationMs: number }
  | { type: "exited"; code: number | null };

export type SessionId = number;

// Mirrors SpawnInfo in src-tauri/src/commands/pty.rs.
export interface SpawnInfo {
  sessionId: SessionId;
  /** Shell integration was installed, so block events are expected. */
  integration: boolean;
}
