// Small pure helpers for display text.

/** `/Users/me/src` → `~/src` when `home` is `/Users/me`. */
export function abbreviatePath(path: string | null, home: string | null): string {
  if (!path) return "";
  if (home) {
    const h = home.replace(/\/+$/, "");
    if (path === h) return "~";
    if (path.startsWith(h + "/")) return "~" + path.slice(h.length);
  }
  return path;
}

/** 850 → `850ms`, 4200 → `4.2s`, 125000 → `2m 5s`. */
export function formatDuration(ms: number): string {
  if (ms < 1000) return `${Math.round(ms)}ms`;
  if (ms < 60_000) return `${(ms / 1000).toFixed(ms < 10_000 ? 1 : 0)}s`;
  const m = Math.floor(ms / 60_000);
  const s = Math.round((ms % 60_000) / 1000);
  return s ? `${m}m ${s}s` : `${m}m`;
}

/**
 * How many terminal rows a block needs: up to its last non-blank line, or the
 * cursor row while it is still running (a prompt may be waiting there).
 * Scans from the end, so it stays cheap for long output.
 */
export function contentRows(length: number, lineAt: (i: number) => string, cursorRow: number | null): number {
  let last = length - 1;
  while (last >= 0 && lineAt(last).trim() === "") last--;
  return Math.max(last, cursorRow ?? -1) + 1;
}
