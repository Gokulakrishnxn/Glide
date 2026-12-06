// Command history, shared by every tab (in memory for now).
import { create } from "zustand";
import { pushHistory } from "@/editor/history";

interface HistoryState {
  entries: string[];
  add(command: string): void;
}

export const useHistory = create<HistoryState>((set) => ({
  entries: [],
  add: (command) => set((s) => ({ entries: pushHistory(s.entries, command) })),
}));
