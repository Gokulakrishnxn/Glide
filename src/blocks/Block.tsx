// One command and its output. Each block owns a small xterm sized to its
// output, so colours, progress bars and prompts render exactly as in a
// classic terminal. A program on the alternate screen (vim, htop) makes the
// block fill the pane until it switches back.
import { useEffect, useRef, useState } from "react";
import * as pty from "@/ipc/pty";
import { useSession, useSessionStore, type BlockInfo } from "@/state/session";
import { abbreviatePath, contentRows, formatDuration } from "@/lib/format";
import { createXterm, type XtermHandle } from "./xterm";
import { RAW, type OutputKey } from "./outputBus";

/** Past this many rows a block scrolls inside itself instead of growing. */
const MAX_ROWS = 1000;

/** `info` null is the preamble: output from before the first prompt. */
export function Block({ info }: { info: BlockInfo | null }) {
  const host = useRef<HTMLDivElement>(null);
  const xt = useRef<XtermHandle | null>(null);
  const refitRef = useRef<() => void>(() => {});
  const refitNowRef = useRef<(withCursor?: boolean) => void>(() => {});
  const [rows, setRows] = useState(0);

  const running = info?.status === "running";
  const runningRef = useRef(running);
  runningRef.current = running;
  const id = info?.id ?? null;
  const key: OutputKey = id ?? RAW;
  const store = useSessionStore();

  const grid = useSession((s) => s.grid);
  const cellHeight = grid.cellHeight;
  const fullscreen = useSession((s) => id !== null && s.fullscreenId === id);
  const selected = useSession((s) => id !== null && s.selectedId === id);
  const home = useSession((s) => s.home);

  // Create the terminal and stream output into it.
  useEffect(() => {
    const handle = createXterm(host.current!, {
      // The DOM renderer: blocks are small, and in testing the WebGL renderer
      // drew nothing in a block's terminal while its command was running.
      webgl: false,
      cols: store.getState().grid.cols,
      // A running block is as tall as the PTY, so a program that draws a
      // whole screen at once (vim, htop) finds the size it was promised.
      rows: runningRef.current ? store.getState().grid.rows : 1,
      scrollback: MAX_ROWS * 4,
      // Transparent, so the block's hover/selected/failed tint shows through.
      allowTransparency: true,
      theme: { ...createTheme(), background: "#00000000" },
      cursorInactiveStyle: "none",
    });
    xt.current = handle;
    const { term } = handle;

    let timer: ReturnType<typeof setTimeout> | undefined;
    /**
     * Size the terminal to its output. While running it is never shorter
     * than the PTY (the block is clipped to its content instead); once done
     * it shrinks to the content. `withCursor` counts the cursor row as
     * content: needed while running, and when growing, because xterm only
     * pulls lines back from scrollback while the cursor row stays on screen.
     */
    const refit = (withCursor = runningRef.current) => {
      const { cols, rows: paneRows } = store.getState().grid;
      const buf = term.buffer.active;
      if (buf.type === "alternate") {
        if (term.cols !== cols || term.rows !== paneRows) term.resize(cols, paneRows);
        return;
      }
      const needed = contentRows(
        buf.length,
        (i) => buf.getLine(i)?.translateToString(true) ?? "",
        withCursor ? buf.baseY + buf.cursorY : null,
      );
      const floor = runningRef.current ? paneRows : 1;
      const target = Math.min(Math.max(needed, floor), MAX_ROWS);
      if (term.cols !== cols || term.rows !== target) term.resize(cols, target);
      setRows(needed);
    };
    // A timer rather than requestAnimationFrame: rAF stops in hidden
    // windows, and output keeps arriving there.
    const scheduleRefit = () => {
      timer ??= setTimeout(() => {
        timer = undefined;
        refit();
      }, 16);
    };
    refitRef.current = scheduleRefit;
    refitNowRef.current = refit;

    const unsubscribe = store.getState().bus.subscribe(key, (data) => term.write(data, scheduleRefit));
    if (!runningRef.current) finish(handle, refit);

    const input = term.onData((data) => {
      const sessionId = store.getState().sessionId;
      if (runningRef.current && sessionId !== null) void pty.write(sessionId, data);
    });
    const bufferChange = term.buffer.onBufferChange((buf) => {
      if (id === null) return;
      const alt = buf.type === "alternate";
      store.getState().set({ fullscreenId: alt ? id : null });
      scheduleRefit();
    });

    // Let the wheel scroll the block list unless this terminal has its own
    // scrollback or a full-screen program wants the events.
    const onWheel = (e: WheelEvent) => {
      if (term.buffer.active.type === "normal" && term.buffer.active.baseY === 0) e.stopPropagation();
    };
    host.current!.addEventListener("wheel", onWheel, { capture: true });
    const hostEl = host.current!;

    if (runningRef.current && store.getState().visible) term.focus();

    return () => {
      clearTimeout(timer);
      hostEl.removeEventListener("wheel", onWheel, { capture: true });
      unsubscribe();
      input.dispose();
      bufferChange.dispose();
      handle.dispose();
      xt.current = null;
    };
  }, [key, id, store]);

  // The command finished: freeze the terminal and free its WebGL context.
  useEffect(() => {
    if (!running && xt.current) finish(xt.current, refitNowRef.current);
  }, [running]);

  useEffect(() => refitRef.current(), [grid]);

  // Keyboard goes to a full-screen program, or to a running command when its
  // tab comes back on screen.
  const visible = useSession((s) => s.visible);
  useEffect(() => {
    if (visible && (fullscreen || running)) xt.current?.term.focus();
  }, [fullscreen, running, visible]);

  const failed = info !== null && info.status === "done" && info.exitCode !== null && info.exitCode !== 0;

  const copy = (text: string) => void navigator.clipboard.writeText(text);
  const copyOutput = () => {
    const term = xt.current?.term;
    if (!term) return;
    const buf = term.buffer.active;
    const lines: string[] = [];
    for (let i = 0; i < buf.length; i++) lines.push(buf.getLine(i)?.translateToString(true) ?? "");
    copy(lines.join("\n").trimEnd());
  };

  return (
    <div
      className="g-block group"
      data-failed={failed || undefined}
      data-selected={selected || undefined}
      data-running={running || undefined}
      onMouseDown={() => {
        if (id !== null && !running) store.getState().set({ selectedId: selected ? null : id });
        else if (running) xt.current?.term.focus();
      }}
    >
      {info && (
        <div className="flex items-start gap-3 px-4 pt-2.5 pb-1">
          <div className="min-w-0 flex-1">
            <div className="flex items-center gap-2 text-[11px] text-fg-muted">
              <span className="truncate">{abbreviatePath(info.cwd, home)}</span>
              {info.status === "done" && info.durationMs !== null && (
                <span className="opacity-70">({formatDuration(info.durationMs)})</span>
              )}
            </div>
            <div className="mono mt-0.5 break-all whitespace-pre-wrap text-[13px] text-fg">{info.command}</div>
          </div>
          <div className="flex shrink-0 items-center gap-1 pt-0.5">
            <div className="flex gap-1 opacity-0 transition-opacity duration-100 group-hover:opacity-100">
              <IconButton title="Copy command" onClick={() => copy(info.command)}>
                <path d="M5 5h7v7H5z M3 10V3h7" />
              </IconButton>
              <IconButton title="Copy output" onClick={copyOutput}>
                <path d="M3 4h10M3 8h10M3 12h6" />
              </IconButton>
            </div>
            {running ? (
              <span className="g-spinner" aria-label="Running" />
            ) : failed ? (
              <span className="mono rounded bg-danger/15 px-1.5 py-px text-[10px] text-danger">{info.exitCode}</span>
            ) : null}
          </div>
        </div>
      )}
      <div
        className={fullscreen ? "g-fullscreen" : "px-4 pb-2.5"}
        // Collapsed rather than display:none, so xterm can still measure the font.
        style={!fullscreen && rows === 0 ? { height: 0, padding: 0, overflow: "hidden" } : undefined}
      >
        <div
          // Clip to the rows that have content; the terminal may be taller.
          style={
            !fullscreen && cellHeight > 0
              ? { height: Math.min(rows, MAX_ROWS) * cellHeight, overflow: "hidden" }
              : undefined
          }
        >
          <div ref={host} />
        </div>
      </div>
    </div>
  );
}

const finished = new WeakSet<XtermHandle>();

/** Freeze a finished block: hide the cursor and stop taking input. */
function finish(handle: XtermHandle, refit: (withCursor?: boolean) => void) {
  if (finished.has(handle)) return;
  finished.add(handle);
  handle.term.options.disableStdin = true;
  // After all pending output: first grow to fit everything (xterm only pulls
  // lines back from scrollback while the cursor is on the last row), then
  // hide the cursor and park it at the top, so shrinking to the content
  // removes blank rows below instead of scrolling output away.
  handle.term.write("", () => {
    refit(true);
    handle.term.write("\x1b[?25l\x1b[H", () => refit(false));
  });
}

const cssVar = (name: string) => getComputedStyle(document.documentElement).getPropertyValue(name).trim();

function createTheme() {
  return { foreground: cssVar("--g-fg"), cursor: cssVar("--g-accent"), selectionBackground: cssVar("--g-selection") };
}

function IconButton({ title, onClick, children }: { title: string; onClick(): void; children: React.ReactNode }) {
  return (
    <button
      title={title}
      aria-label={title}
      onMouseDown={(e) => e.stopPropagation()}
      onClick={onClick}
      className="grid h-6 w-6 place-items-center rounded text-fg-muted hover:bg-surface-2 hover:text-fg"
    >
      <svg viewBox="0 0 16 16" width="13" height="13" fill="none" stroke="currentColor" strokeWidth="1.4">
        {children}
      </svg>
    </button>
  );
}
