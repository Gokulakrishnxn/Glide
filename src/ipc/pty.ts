// Typed wrappers around the PTY commands. The only module that knows their names.
import { Channel, invoke } from "@tauri-apps/api/core";
import type { SessionEvent, SessionId } from "./types";

export interface SpawnOptions {
  shell?: string;
  cwd?: string;
  cols: number;
  rows: number;
}

export async function spawn(opts: SpawnOptions, onEvent: (e: SessionEvent) => void): Promise<SessionId> {
  const channel = new Channel<SessionEvent>();
  channel.onmessage = onEvent;
  return invoke<SessionId>("pty_spawn", { opts, onEvent: channel });
}

export const write = (sessionId: SessionId, data: string) => invoke<void>("pty_write", { sessionId, data });
export const resize = (sessionId: SessionId, cols: number, rows: number) =>
  invoke<void>("pty_resize", { sessionId, cols, rows });
export const kill = (sessionId: SessionId) => invoke<void>("pty_kill", { sessionId });
