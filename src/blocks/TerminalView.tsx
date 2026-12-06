// One terminal pane (one tab). It starts the shell and routes its events:
// output to the session's output bus, everything else to its session store.
// With shell integration it shows blocks above an input editor; without, a
// classic full-pane terminal.
import { useEffect, useRef } from "react";
import { homeDir } from "@tauri-apps/api/path";
import * as pty from "@/ipc/pty";
import { runningBlock, SessionContext, useSession, useSessionStore, type SessionStore } from "@/state/session";
import { ContextBar } from "@/editor/ContextBar";
import { InputEditor } from "@/editor/InputEditor";
import { BlockList } from "./BlockList";
import { RawTerminal } from "./RawTerminal";
import { createXterm } from "./xterm";
import { RAW } from "./outputBus";

/** How long to wait for the first shell-integration mark before going raw. */
const DETECT_TIMEOUT_MS = 4000;

interface Props {
  session: SessionStore;
  /** This tab is the one on screen. */
  visible: boolean;
  /** Start a fresh shell in place of one that exited. */
  onRestart(): void;
}

export function TerminalView({ session, visible, onRestart }: Props) {
  useEffect(() => session.getState().set({ visible }), [session, visible]);
  return (
    <SessionContext.Provider value={session}>
      <Pane onRestart={onRestart} />
    </SessionContext.Provider>
  );
}

function Pane({ onRestart }: { onRestart(): void }) {
  const measureHost = useRef<HTMLDivElement>(null);
  const pane = useRef<HTMLDivElement>(null);
  const mode = useSession((s) => s.mode);
  const session = useSessionStore();

  useEffect(() => {
    const store = session.getState;
    const bus = store().bus;
    homeDir()
      .then((h) => store().set({ home: h }))
      .catch(() => {});

    let disposed = false;
    let sessionId: number | undefined;
    let detectTimer: ReturnType<typeof setTimeout> | undefined;
    let measurer: ReturnType<typeof createXterm> | undefined;
    let ro: ResizeObserver | undefined;

    // An invisible terminal the size of the pane gives the exact grid that
    // xterm would use, so blocks and the PTY agree on columns. It is created
    // once the web font is loaded, or it would measure the fallback font.
    const measure = () => {
      if (!measurer) return;
      const d = measurer.fit.proposeDimensions();
      if (!d || !Number.isFinite(d.cols) || d.cols < 2 || d.rows < 1) return;
      // The measurer is one row tall, so its screen height is one cell.
      const screen = measurer.term.element?.querySelector(".xterm-screen");
      const cellHeight = screen ? screen.getBoundingClientRect().height / measurer.term.rows : 0;
      const { grid, sessionId, mode } = store();
      if (grid.cols === d.cols && grid.rows === d.rows && grid.cellHeight === cellHeight) return;
      store().set({ grid: { cols: d.cols, rows: d.rows, cellHeight } });
      // Raw mode sizes the PTY from its own terminal.
      if (sessionId !== null && mode !== "raw") void pty.resize(sessionId, d.cols, d.rows);
    };

    const start = () => {
      if (disposed) return;
      measurer = createXterm(measureHost.current!, { webgl: false, rows: 1, cols: 10 });
      measure();
      ro = new ResizeObserver(measure);
      ro.observe(pane.current!);

      const { cols, rows } = store().grid;
      const cwd = store().startCwd ?? undefined;
      pty
        .spawn({ cols, rows, cwd }, (e) => {
          if (disposed) return;
          if (e.type === "output") {
            if (e.blockId === null && !store().preamble) store().set({ preamble: true });
            bus.append(e.blockId ?? RAW, e.data);
          } else {
            store().handleEvent(e);
          }
        })
        .then((info) => {
          if (disposed) return void pty.kill(info.sessionId);
          sessionId = info.sessionId;
          store().set({ sessionId });
          if (!info.integration) store().set({ mode: "raw" });
          else
            detectTimer = setTimeout(() => {
              if (store().mode === "detecting") store().set({ mode: "raw" });
            }, DETECT_TIMEOUT_MS);
        })
        .catch((err) => {
          if (disposed) return;
          bus.append(RAW, `\x1b[31mfailed to start shell: ${err}\x1b[0m\r\n`);
          store().set({ mode: "raw" });
        });
    };
    document.fonts.load('13px "JetBrains Mono"').then(start, start);

    return () => {
      disposed = true;
      clearTimeout(detectTimer);
      ro?.disconnect();
      if (sessionId !== undefined) void pty.kill(sessionId);
      measurer?.dispose();
    };
  }, [session]);

  return (
    <div ref={pane} className="relative flex h-full flex-col">
      <div ref={measureHost} aria-hidden className="g-measure" />
      {mode === "raw" ? <RawTerminal /> : mode === "blocks" ? <BlocksPane onRestart={onRestart} /> : <Starting />}
    </div>
  );
}

function BlocksPane({ onRestart }: { onRestart(): void }) {
  const running = useSession((s) => runningBlock(s) !== null);
  const atPrompt = useSession((s) => s.atPrompt);
  const visible = useSession((s) => s.visible);
  const exited = useSession((s) => s.exited);

  return (
    <>
      <BlockList />
      {exited ? (
        <div className="g-input flex items-center justify-between text-fg-muted">
          <span>Shell exited{exited.code !== null ? ` with code ${exited.code}` : ""}.</span>
          <button className="rounded-md bg-surface-2 px-3 py-1 text-fg hover:bg-border" onClick={onRestart}>
            Restart
          </button>
        </div>
      ) : (
        <div className="g-input">
          {running ? (
            <div className="flex items-center gap-2 text-[12px] text-fg-muted">
              <span className="g-spinner" />
              Running · input goes to the command · <kbd className="mono">⌃C</kbd> to interrupt
            </div>
          ) : null}
          <div className={running ? "hidden" : "flex flex-col gap-2"}>
            <ContextBar />
            <div className="flex items-start gap-2">
              <span className="mono pt-px text-[13.5px] leading-[1.5] text-accent">❯</span>
              <InputEditor active={visible && atPrompt && !running} />
            </div>
          </div>
        </div>
      )}
    </>
  );
}

function Starting() {
  return <div className="flex flex-1 items-center justify-center text-[12px] text-fg-muted">Starting shell…</div>;
}
