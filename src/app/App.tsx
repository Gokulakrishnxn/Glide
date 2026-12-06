import { useEffect } from "react";
import { TerminalView } from "@/blocks/TerminalView";
import { startAgentUsagePolling } from "@/agents/usageStore";
import { useTabs } from "@/state/tabs";
import { TabBar } from "./TabBar";

export function App() {
  const tabs = useTabs((s) => s.tabs);
  const activeKey = useTabs((s) => s.activeKey);

  useEffect(() => startAgentUsagePolling(), []);

  // ⌘T opens a tab; ⌘1–⌘9 switch to one (⌘9 is always the last).
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!e.metaKey || e.ctrlKey || e.altKey) return;
      const { tabs, newTab, activate } = useTabs.getState();
      if (e.key === "t" && !e.shiftKey) {
        newTab();
      } else if (/^[1-9]$/.test(e.key)) {
        const tab = e.key === "9" ? tabs[tabs.length - 1] : tabs[Number(e.key) - 1];
        if (!tab) return;
        activate(tab.key);
      } else {
        return;
      }
      e.preventDefault();
      e.stopPropagation();
    };
    window.addEventListener("keydown", onKey, { capture: true });
    return () => window.removeEventListener("keydown", onKey, { capture: true });
  }, []);

  return (
    <div className="flex h-full flex-col">
      <TabBar />
      <div className="relative min-h-0 flex-1">
        {/* Every tab stays mounted so its shell keeps running. Hidden tabs use
            visibility rather than display:none, so xterm can still measure. */}
        {tabs.map((t) => (
          <div
            key={t.key}
            className={`absolute inset-0 ${t.key === activeKey ? "" : "pointer-events-none invisible"}`}
          >
            <TerminalView
              session={t.session}
              visible={t.key === activeKey}
              onRestart={() => useTabs.getState().restart(t.key)}
            />
          </div>
        ))}
      </div>
    </div>
  );
}
