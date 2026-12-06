// xterm.js setup shared by every terminal view.
import { Terminal, type ITerminalInitOnlyOptions, type ITerminalOptions } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import { Unicode11Addon } from "@xterm/addon-unicode11";
import { WebglAddon } from "@xterm/addon-webgl";
import "@xterm/xterm/css/xterm.css";

export interface XtermHandle {
  term: Terminal;
  fit: FitAddon;
  dispose(): void;
}

/** Read the current design tokens so the terminal matches the UI theme. */
export function xtermThemeFromCss(): ITerminalOptions["theme"] {
  const css = getComputedStyle(document.documentElement);
  const v = (name: string) => css.getPropertyValue(name).trim();
  return {
    background: v("--g-bg"),
    foreground: v("--g-fg"),
    cursor: v("--g-accent"),
    selectionBackground: v("--g-selection"),
  };
}

export function createXterm(
  host: HTMLElement,
  opts: { webgl?: boolean } & ITerminalOptions & ITerminalInitOnlyOptions = {},
): XtermHandle {
  const { webgl = true, ...termOpts } = opts;
  const term = new Terminal({
    fontFamily: '"JetBrains Mono", ui-monospace, Menlo, monospace',
    fontSize: 13,
    lineHeight: 1.25,
    cursorBlink: true,
    allowProposedApi: true, // needed by the unicode11 addon
    scrollback: 100_000,
    theme: xtermThemeFromCss(),
    ...termOpts,
  });
  const fit = new FitAddon();
  term.loadAddon(fit);
  const unicode = new Unicode11Addon();
  term.loadAddon(unicode);
  term.unicode.activeVersion = "11";
  term.open(host);

  // WebGL is much faster for heavy output, but browsers cap the number of
  // live WebGL contexts. Fall back to the DOM renderer if it fails or the
  // context is lost (e.g. GPU reset).
  let gl: WebglAddon | undefined;
  if (webgl) {
    try {
      gl = new WebglAddon();
      gl.onContextLoss(() => gl?.dispose());
      term.loadAddon(gl);
    } catch {
      gl = undefined;
    }
  }
  return {
    term,
    fit,
    dispose() {
      gl?.dispose();
      term.dispose();
    },
  };
}
