// A classic, full-pane terminal: every keystroke goes straight to the PTY.
// Used for raw mode and, at this stage, as the only view.
import { useEffect, useRef } from "react";
import * as pty from "@/ipc/pty";
import { createXterm } from "./xterm";

export function TerminalView() {
  const host = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const { term, fit, dispose } = createXterm(host.current!);
    fit.fit();
    let sessionId: number | undefined;
    let disposed = false;

    pty
      .spawn({ cols: term.cols, rows: term.rows }, (e) => {
        if (e.type === "output") term.write(e.data);
        else if (e.type === "exited") term.write(`\r\n[process exited ${e.code ?? ""}]\r\n`);
      })
      .then((id) => {
        if (disposed) return void pty.kill(id);
        sessionId = id;
      })
      .catch((err) => term.write(`\x1b[31mfailed to start shell: ${err}\x1b[0m\r\n`));

    const input = term.onData((d) => sessionId !== undefined && pty.write(sessionId, d));
    const resized = term.onResize(({ cols, rows }) => sessionId !== undefined && pty.resize(sessionId, cols, rows));
    const ro = new ResizeObserver(() => fit.fit());
    ro.observe(host.current!);
    term.focus();

    return () => {
      disposed = true;
      ro.disconnect();
      input.dispose();
      resized.dispose();
      if (sessionId !== undefined) pty.kill(sessionId);
      dispose();
    };
  }, []);

  return <div ref={host} className="h-full w-full px-3 py-2" />;
}
