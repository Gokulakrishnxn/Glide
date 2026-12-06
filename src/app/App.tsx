import { TerminalView } from "@/blocks/TerminalView";

export function App() {
  return (
    <div className="flex h-full flex-col">
      {/* Space for the macOS traffic lights (overlay title bar) and drag region. */}
      <div data-tauri-drag-region className="h-8 shrink-0" />
      <div className="min-h-0 flex-1">
        <TerminalView />
      </div>
    </div>
  );
}
