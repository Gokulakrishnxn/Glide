// One terminal session as the UI sees it: blocks, prompt context and mode.
// Every tab has its own session store, handed down through SessionContext.
import { createContext, useContext } from "react";
import { createStore, useStore, type StoreApi } from "zustand";
import type { SessionEvent, SessionId } from "@/ipc/types";
import { OutputBus } from "@/blocks/outputBus";

/**
 * - detecting: shell started, waiting to see whether integration works
 * - blocks: shell integration on; each command is a block
 * - raw: no integration; one classic full-pane terminal
 */
export type Mode = "detecting" | "blocks" | "raw";

export interface BlockInfo {
  id: number;
  command: string;
  cwd: string | null;
  startedAt: number;
  status: "running" | "done";
  exitCode: number | null;
  durationMs: number | null;
}

export interface SessionState {
  sessionId: SessionId | null;
  /** Directory to start the shell in (a new tab opens where the last one was). */
  startCwd: string | null;
  /** Terminal output per block, kept outside React state. */
  bus: OutputBus;
  mode: Mode;
  blocks: BlockInfo[];
  /** Output arrived before the first prompt (rc-file messages and the like). */
  preamble: boolean;
  cwd: string | null;
  gitBranch: string | null;
  home: string | null;
  /** The shell is at its prompt, ready for a command. */
  atPrompt: boolean;
  lastExit: number | null;
  exited: { code: number | null } | null;
  /** Block whose program is using the alternate screen (vim, htop...). */
  fullscreenId: number | null;
  selectedId: number | null;
  /** Terminal grid of the pane, measured with the xterm font. */
  grid: { cols: number; rows: number; cellHeight: number };
  /** This session's tab is the one on screen. */
  visible: boolean;

  handleEvent(e: SessionEvent): void;
  set(patch: Partial<SessionState>): void;
  /** Ctrl+L: remove finished blocks from view. */
  clearBlocks(): void;
}

export type SessionStore = StoreApi<SessionState>;

export function createSessionStore(startCwd: string | null = null): SessionStore {
  return createStore<SessionState>((set) => ({
    sessionId: null,
    startCwd,
    bus: new OutputBus(),
    mode: "detecting",
    blocks: [],
    preamble: false,
    cwd: null,
    gitBranch: null,
    home: null,
    atPrompt: false,
    lastExit: null,
    exited: null,
    fullscreenId: null,
    selectedId: null,
    grid: { cols: 80, rows: 24, cellHeight: 0 },
    visible: true,

    set: (patch) => set(patch),
    clearBlocks: () =>
      set((s) => ({ blocks: s.blocks.filter((b) => b.status === "running"), preamble: false, selectedId: null })),

    handleEvent: (e) =>
      set((s) => {
        switch (e.type) {
          case "integrationDetected":
            return { mode: "blocks" };
          case "promptReady":
            return { atPrompt: true, cwd: e.cwd, gitBranch: e.gitBranch };
          case "blockStarted":
            return {
              atPrompt: false,
              selectedId: null,
              blocks: [
                ...s.blocks,
                {
                  id: e.blockId,
                  command: e.command,
                  cwd: e.cwd,
                  startedAt: e.startedAt,
                  status: "running",
                  exitCode: null,
                  durationMs: null,
                },
              ],
            };
          case "blockFinished":
            return {
              lastExit: e.exitCode,
              fullscreenId: s.fullscreenId === e.blockId ? null : s.fullscreenId,
              blocks: s.blocks.map((b) =>
                b.id === e.blockId ? { ...b, status: "done", exitCode: e.exitCode, durationMs: e.durationMs } : b,
              ),
            };
          case "exited":
            return { exited: { code: e.code }, atPrompt: false };
          case "output":
            return {}; // output goes through the output bus, not React state
        }
      }),
  }));
}

export const SessionContext = createContext<SessionStore | null>(null);

/** The session store of the enclosing tab, for `getState()` in callbacks. */
export function useSessionStore(): SessionStore {
  const store = useContext(SessionContext);
  if (!store) throw new Error("useSession outside a SessionContext");
  return store;
}

/** Select from the enclosing tab's session state. */
export function useSession<T>(selector: (s: SessionState) => T): T {
  return useStore(useSessionStore(), selector);
}

export const runningBlock = (s: SessionState) => s.blocks.find((b) => b.status === "running") ?? null;
