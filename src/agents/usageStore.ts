// Live agent usage per tab. One timer polls every tab whose running command is
// an agent CLI (claude, codex, gemini); a tab drops out when its agent exits.
import { create } from "zustand";
import { agentUsage, releaseAgentUsage, type Agent, type AgentUsage } from "@/ipc/agents";
import { runningBlock } from "@/state/session";
import { useTabs } from "@/state/tabs";
import { detectAgent, isResumed } from "./usage";

export interface TabUsage {
  agent: Agent;
  /** Null while the agent starts and has not written its session log yet. */
  usage: AgentUsage | null;
}

interface AgentUsageState {
  byTab: Record<number, TabUsage>;
}

export const useAgentUsage = create<AgentUsageState>(() => ({ byTab: {} }));

const POLL_MS = 1500;

/** Starts polling; returns a function that stops it. */
export function startAgentUsagePolling(): () => void {
  let busy = false;
  const tick = async () => {
    if (busy) return;
    busy = true;
    try {
      const next: Record<number, TabUsage> = {};
      const prev = useAgentUsage.getState().byTab;
      await Promise.all(
        useTabs.getState().tabs.map(async (t) => {
          const s = t.session.getState();
          const block = runningBlock(s);
          const cwd = block?.cwd ?? s.cwd;
          const agent = block ? detectAgent(block.command) : null;
          if (!block || !cwd || !agent) return;
          const kept = prev[t.key]?.agent === agent ? prev[t.key]!.usage : null;
          try {
            const usage = await agentUsage(t.key, agent, cwd, block.startedAt, isResumed(agent, block.command));
            next[t.key] = { agent, usage: usage ?? kept };
          } catch {
            next[t.key] = { agent, usage: kept };
          }
        }),
      );
      for (const key of Object.keys(prev).map(Number)) {
        if (!(key in next)) void releaseAgentUsage(key).catch(() => {});
      }
      if (JSON.stringify(prev) !== JSON.stringify(next)) useAgentUsage.setState({ byTab: next });
    } finally {
      busy = false;
    }
  };
  void tick();
  const id = setInterval(tick, POLL_MS);
  return () => clearInterval(id);
}
