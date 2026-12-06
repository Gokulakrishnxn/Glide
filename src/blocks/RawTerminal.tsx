// A classic, full-pane terminal: every keystroke goes straight to the PTY.
// Used when the shell has no Glide integration (raw mode).
import { useEffect, useRef } from "react";
import * as pty from "@/ipc/pty";
import { useSession, useSessionStore } from "@/state/session";
import { createXterm } from "./xterm";
import { RAW } from "./outputBus";

export function RawTerminal() {
  const host = useRef<HTMLDivElement>(null);
  const sessionId = useSession((s) => s.sessionId);
  const store = useSessionStore();
  const visible = useSession((s) => s.visible);
  const termRef = useRef<ReturnType<typeof createXterm>["term"] | null>(null);

  useEffect(() => {
    const { term, fit, dispose } = createXterm(host.current!);
    termRef.current = term;
    fit.fit();
    const unsubscribe = store.getState().bus.subscribe(RAW, (data) => term.write(data));
    const send = () => sessionId !== null && void pty.resize(sessionId, term.cols, term.rows);
    send();
    const input = term.onData((d) => sessionId !== null && void pty.write(sessionId, d));
    const resized = term.onResize(send);
    const ro = new ResizeObserver(() => fit.fit());
    ro.observe(host.current!);

    return () => {
      ro.disconnect();
      unsubscribe();
      input.dispose();
      resized.dispose();
      dispose();
      termRef.current = null;
    };
  }, [sessionId, store]);

  useEffect(() => {
    if (visible) termRef.current?.focus();
  }, [visible, sessionId]);

  return <div ref={host} className="h-full w-full px-3 py-2" />;
}
