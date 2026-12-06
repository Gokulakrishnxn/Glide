// Terminal output per block, kept outside React so output that arrives before
// a block's xterm has mounted (or while it remounts) is replayed to it. Each
// session has its own bus.

/** Key for output that belongs to no block: raw mode, or before integration. */
export const RAW = "raw";
export type OutputKey = number | typeof RAW;

type Listener = (data: string) => void;

export class OutputBus {
  private chunks = new Map<OutputKey, string[]>();
  private listeners = new Map<OutputKey, Set<Listener>>();

  append(key: OutputKey, data: string): void {
    let list = this.chunks.get(key);
    if (!list) this.chunks.set(key, (list = []));
    list.push(data);
    this.listeners.get(key)?.forEach((fn) => fn(data));
  }

  /** Call `fn` with everything written so far, then with each new chunk. */
  subscribe(key: OutputKey, fn: Listener): () => void {
    const past = this.chunks.get(key);
    if (past?.length) fn(past.join(""));
    let set = this.listeners.get(key);
    if (!set) this.listeners.set(key, (set = new Set()));
    set.add(fn);
    return () => void set.delete(fn);
  }
}
