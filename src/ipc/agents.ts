// Typed wrappers around the agent usage commands (see glide-core agent_usage).
import { invoke } from "@tauri-apps/api/core";

export type Agent = "claude" | "codex" | "gemini";

export interface PlanLimit {
  /** 300 = 5 hours, 10080 = a week. */
  windowMinutes: number;
  usedPercent: number;
  /** Unix seconds. */
  resetsAt: number | null;
}

export interface AgentUsage {
  sessionId: string;
  model: string | null;
  /** Tokens of context the latest request used. */
  contextTokens: number;
  contextWindow: number;
  /** Session totals; inputTokens excludes cache reads and writes. */
  inputTokens: number;
  outputTokens: number;
  cacheReadTokens: number;
  cacheWriteTokens: number;
  /** Plan limits, where the agent records them (Codex does). */
  limits: PlanLimit[];
}

/** Null until the agent has written its session log. */
export const agentUsage = (key: number, agent: Agent, cwd: string, startedAtMs: number, resumed: boolean) =>
  invoke<AgentUsage | null>("agent_usage", { key: String(key), agent, cwd, startedAtMs, resumed });

export const releaseAgentUsage = (key: number) => invoke<void>("agent_usage_release", { key: String(key) });
