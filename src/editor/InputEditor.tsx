// The command input: a real text editor (CodeMirror 6) instead of the shell's
// line editor, with shell syntax colours, multi-line editing and history.
import { useEffect, useRef } from "react";
import { EditorState, Prec } from "@codemirror/state";
import { EditorView, keymap, placeholder } from "@codemirror/view";
import { defaultKeymap, history, historyKeymap, insertNewline } from "@codemirror/commands";
import { HighlightStyle, StreamLanguage, syntaxHighlighting } from "@codemirror/language";
import { shell } from "@codemirror/legacy-modes/mode/shell";
import { tags as t } from "@lezer/highlight";
import * as pty from "@/ipc/pty";
import { useSessionStore } from "@/state/session";
import { useHistory } from "@/state/history";
import { HistoryCursor } from "./history";

const highlight = HighlightStyle.define([
  { tag: t.keyword, color: "var(--g-accent)" },
  { tag: [t.string, t.special(t.string)], color: "var(--g-success)" },
  { tag: t.comment, color: "var(--g-fg-muted)", fontStyle: "italic" },
  { tag: [t.variableName, t.special(t.variableName), t.definition(t.variableName)], color: "var(--g-warning)" },
  { tag: [t.number, t.operator], color: "var(--g-danger)" },
  { tag: t.standard(t.variableName), color: "var(--g-accent)" },
]);

const theme = EditorView.theme({
  "&": { color: "var(--g-fg)", backgroundColor: "transparent", fontSize: "13.5px" },
  "&.cm-focused": { outline: "none" },
  ".cm-scroller": { fontFamily: "var(--font-mono)", lineHeight: "1.5", maxHeight: "40vh", overflow: "auto" },
  ".cm-content": { padding: "0", caretColor: "var(--g-accent)" },
  ".cm-line": { padding: "0" },
  ".cm-cursor": { borderLeft: "2px solid var(--g-accent)" },
  ".cm-placeholder": { color: "var(--g-fg-muted)" },
  "&.cm-focused .cm-selectionBackground, .cm-selectionBackground": { backgroundColor: "var(--g-selection)" },
});

export function InputEditor({ active }: { active: boolean }) {
  const host = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView | null>(null);
  const store = useSessionStore();

  useEffect(() => {
    let cursor: HistoryCursor | null = null;
    let navigating = false;

    const setDoc = (v: EditorView, text: string) => {
      navigating = true;
      v.dispatch({ changes: { from: 0, to: v.state.doc.length, insert: text }, selection: { anchor: text.length } });
      navigating = false;
    };

    const submit = (v: EditorView) => {
      const s = store.getState();
      const command = v.state.doc.toString();
      if (s.sessionId === null || !s.atPrompt || !command.trim()) return true;
      useHistory.getState().add(command);
      s.set({ atPrompt: false }); // no double submit while the block starts
      cursor = null;
      setDoc(v, "");
      pty.runCommand(s.sessionId, command).catch((err) => {
        console.error("run command failed", err);
        s.set({ atPrompt: true });
      });
      return true;
    };

    const up = (v: EditorView) => {
      const { head } = v.state.selection.main;
      if (v.state.doc.lineAt(head).number !== 1) return false;
      cursor ??= new HistoryCursor(useHistory.getState().entries);
      const entry = cursor.prev(v.state.doc.toString());
      if (entry !== null) setDoc(v, entry);
      return true;
    };

    const down = (v: EditorView) => {
      const { head } = v.state.selection.main;
      if (!cursor || v.state.doc.lineAt(head).number !== v.state.doc.lines) return false;
      const entry = cursor.next();
      if (entry !== null) setDoc(v, entry);
      return true;
    };

    view.current = new EditorView({
      parent: host.current!,
      state: EditorState.create({
        extensions: [
          Prec.highest(
            keymap.of([
              { key: "Enter", run: submit },
              { key: "Shift-Enter", run: insertNewline },
              { key: "ArrowUp", run: up },
              { key: "ArrowDown", run: down },
              { key: "Ctrl-c", run: (v) => (setDoc(v, ""), (cursor = null), true) },
              { key: "Ctrl-l", run: () => (store.getState().clearBlocks(), true) },
            ]),
          ),
          history(),
          keymap.of([...defaultKeymap, ...historyKeymap]),
          StreamLanguage.define(shell),
          syntaxHighlighting(highlight),
          EditorView.lineWrapping,
          EditorView.contentAttributes.of({ autocapitalize: "off", autocorrect: "off", spellcheck: "false" }),
          placeholder("Run a command…"),
          theme,
          EditorView.updateListener.of((u) => {
            // Typing starts a fresh walk through history.
            if (u.docChanged && !navigating) cursor = null;
          }),
        ],
      }),
    });

    return () => {
      view.current?.destroy();
      view.current = null;
    };
  }, []);

  useEffect(() => {
    if (active) view.current?.focus();
  }, [active]);

  return <div ref={host} className="min-w-0 flex-1" onMouseDown={() => view.current?.focus()} />;
}
