// The open tabs. Each tab is one shell with its own session store.
import { create } from "zustand";
import { createSessionStore, type SessionStore } from "./session";

export interface Tab {
  /** Stable React key; a restarted shell gets a new one. */
  key: number;
  session: SessionStore;
}

interface TabsState {
  tabs: Tab[];
  activeKey: number;
  /** Open a new shell, in the active tab's directory, and switch to it. */
  newTab(): void;
  closeTab(key: number): void;
  activate(key: number): void;
  /** Replace a tab's exited shell with a fresh one in the same place. */
  restart(key: number): void;
}

let nextKey = 1;
const makeTab = (cwd: string | null = null): Tab => ({ key: nextKey++, session: createSessionStore(cwd) });

const first = makeTab();

export const useTabs = create<TabsState>((set, get) => ({
  tabs: [first],
  activeKey: first.key,

  newTab: () => {
    const active = get().tabs.find((t) => t.key === get().activeKey);
    const tab = makeTab(active?.session.getState().cwd ?? null);
    set((s) => ({ tabs: [...s.tabs, tab], activeKey: tab.key }));
  },

  closeTab: (key) =>
    set((s) => {
      if (s.tabs.length === 1) return {};
      const i = s.tabs.findIndex((t) => t.key === key);
      const tabs = s.tabs.filter((t) => t.key !== key);
      // Closing the active tab activates its right neighbour, else the left.
      const activeKey = s.activeKey === key ? tabs[Math.min(i, tabs.length - 1)]!.key : s.activeKey;
      return { tabs, activeKey };
    }),

  activate: (key) => set({ activeKey: key }),

  restart: (key) =>
    set((s) => {
      const old = s.tabs.find((t) => t.key === key);
      if (!old) return {};
      const tab = makeTab(old.session.getState().cwd);
      return {
        tabs: s.tabs.map((t) => (t.key === key ? tab : t)),
        activeKey: s.activeKey === key ? tab.key : s.activeKey,
      };
    }),
}));
