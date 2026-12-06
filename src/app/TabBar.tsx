// The tabs, drawn in the title bar beside the window controls. "+" opens a
// new shell in the current tab's directory.
import { useStore } from "zustand";
import { UsageRing } from "@/agents/UsageRing";
import { useAgentUsage } from "@/agents/usageStore";
import { contextPercent, usageLevel } from "@/agents/usage";
import { runningBlock } from "@/state/session";
import { useTabs, type Tab } from "@/state/tabs";

export function TabBar() {
  const tabs = useTabs((s) => s.tabs);
  const activeKey = useTabs((s) => s.activeKey);
  const newTab = useTabs((s) => s.newTab);

  return (
    // The bar itself drags the window; the tabs and buttons inside do not.
    <div data-tauri-drag-region className="flex h-9 shrink-0 items-end gap-1 border-b border-border pr-2 pl-[78px]">
      <div className="flex min-w-0 items-end gap-1 overflow-x-auto [scrollbar-width:none]">
        {tabs.map((t, i) => (
          <TabButton key={t.key} tab={t} index={i} active={t.key === activeKey} closable={tabs.length > 1} />
        ))}
      </div>
      <button
        title="New tab (⌘T)"
        aria-label="New tab"
        onClick={newTab}
        className="mb-1 grid h-6 w-6 shrink-0 place-items-center rounded-md text-fg-muted hover:bg-surface-2 hover:text-fg"
      >
        <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" strokeWidth="1.5">
          <path d="M8 3v10M3 8h10" />
        </svg>
      </button>
      <div data-tauri-drag-region className="h-full min-w-4 flex-1" />
      <UsageRing />
    </div>
  );
}

function TabButton({ tab, index, active, closable }: { tab: Tab; index: number; active: boolean; closable: boolean }) {
  const title = useStore(tab.session, (s) => {
    const running = runningBlock(s);
    if (running?.command) return running.command.split("\n")[0]!;
    return basename(s.cwd) ?? "Shell";
  });
  const running = useStore(tab.session, (s) => runningBlock(s) !== null);
  const exited = useStore(tab.session, (s) => s.exited !== null);
  const agentLevel = useAgentUsage((s) => {
    const u = s.byTab[tab.key]?.usage;
    return u ? usageLevel(contextPercent(u)) : null;
  });
  const { activate, closeTab } = useTabs.getState();

  return (
    <div
      role="tab"
      aria-selected={active}
      title={index < 9 ? `${title} (⌘${index + 1})` : title}
      onMouseDown={(e) => {
        if (e.button === 1) closeTab(tab.key); // middle click closes
        else if (e.button === 0) activate(tab.key);
      }}
      className={`group flex h-7 max-w-52 min-w-24 cursor-default items-center gap-1.5 rounded-t-md px-2.5 text-[12px] transition-colors duration-100 ${
        active ? "bg-surface text-fg" : "text-fg-muted hover:bg-surface/60 hover:text-fg"
      }`}
    >
      {running ? (
        <span
          className={`h-1.5 w-1.5 shrink-0 rounded-full ${
            agentLevel === "critical" ? "bg-danger" : agentLevel === "warn" ? "bg-warning" : "bg-accent"
          }`}
          aria-label={agentLevel && agentLevel !== "ok" ? "Running, agent context nearly full" : "Running"}
        />
      ) : exited ? (
        <span className="h-1.5 w-1.5 shrink-0 rounded-full bg-fg-muted/50" aria-label="Exited" />
      ) : null}
      <span className="mono min-w-0 flex-1 truncate">{title}</span>
      {closable && (
        <button
          title="Close tab"
          aria-label="Close tab"
          onMouseDown={(e) => e.stopPropagation()}
          onClick={() => closeTab(tab.key)}
          className={`grid h-4 w-4 shrink-0 place-items-center rounded hover:bg-border ${
            active ? "opacity-60 hover:opacity-100" : "opacity-0 group-hover:opacity-60 hover:opacity-100"
          }`}
        >
          <svg viewBox="0 0 16 16" width="10" height="10" fill="none" stroke="currentColor" strokeWidth="1.8">
            <path d="M4 4l8 8M12 4l-8 8" />
          </svg>
        </button>
      )}
    </div>
  );
}

function basename(path: string | null): string | null {
  if (!path) return null;
  const parts = path.split("/").filter(Boolean);
  return parts[parts.length - 1] ?? "/";
}
