// Up/Down navigation through previous commands, like a shell's history.

export class HistoryCursor {
  private index: number;
  private draft = "";

  constructor(private readonly entries: readonly string[]) {
    this.index = entries.length;
  }

  /** The previous entry, or null at the oldest. `current` is kept as the draft. */
  prev(current: string): string | null {
    if (this.index === 0) return null;
    if (this.index === this.entries.length) this.draft = current;
    this.index--;
    return this.entries[this.index]!;
  }

  /** The next entry, the saved draft past the newest, or null if already there. */
  next(): string | null {
    if (this.index >= this.entries.length) return null;
    this.index++;
    return this.index === this.entries.length ? this.draft : this.entries[this.index]!;
  }
}

/** Add `command` to `history`, skipping blanks and an immediate repeat. */
export function pushHistory(history: readonly string[], command: string): string[] {
  if (!command.trim() || history[history.length - 1] === command) return [...history];
  return [...history, command];
}
