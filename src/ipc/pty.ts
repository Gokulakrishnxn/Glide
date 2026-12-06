// Typed wrappers around the PTY commands. The only module that knows their names.
import { Channel, invoke } from "@tauri-apps/api/core";
import type { SessionEvent, SessionId, SpawnInfo } from "./types";

export interface SpawnOptions {
  shell?: string;
  cwd?: string;
  cols: number;
  rows: number;
}

export async function spawn(opts: SpawnOptions, onEvent: (e: SessionEvent) => void): Promise<SpawnInfo> {
  const channel = new Channel<SessionEvent>();
  channel.onmessage = onEvent;
  return invoke<SpawnInfo>("pty_spawn", { opts, onEvent: channel });
}

export const write = (sessionId: SessionId, data: string) => invoke<void>("pty_write", { sessionId, data });
/** Run a command at the shell prompt; it becomes a new block. */
export const runCommand = (sessionId: SessionId, command: string) =>
  invoke<void>("pty_run_command", { sessionId, command });
export const resize = (sessionId: SessionId, cols: number, rows: number) =>
  invoke<void>("pty_resize", { sessionId, cols, rows });
export const kill = (sessionId: SessionId) => invoke<void>("pty_kill", { sessionId });
