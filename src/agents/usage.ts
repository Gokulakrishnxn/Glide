// Pure helpers for the agent usage ring.
import type { Agent, AgentUsage } from "@/ipc/agents";

export const AGENT_NAME: Record<Agent, string> = { claude: "Claude", codex: "Codex", gemini: "Gemini" };

/** The command each agent uses to shrink its context. */
export const COMPACT_COMMAND: Record<Agent, string> = { claude: "/compact", codex: "/compact", gemini: "/compress" };

const ASSIGNMENT = /^[A-Za-z_][A-Za-z0-9_]*=/;

/** The words of a command line from its program on: `FOO=1 env codex -m x` → ["codex", "-m", "x"]. */
function programWords(command: string): string[] {
  const words = command.trim().split(/\s+/).filter(Boolean);
  let i = 0;
  while (i < words.length && ASSIGNMENT.test(words[i]!)) i++;
  if (words[i] === "env" || words[i] === "exec" || words[i] === "command") i++;
  while (i < words.length && ASSIGNMENT.test(words[i]!)) i++;
  return words.slice(i);
}

/** Which agent CLI a command line starts, if any. */
export function detectAgent(command: string): Agent | null {
  const prog = programWords(command)[0]?.split("/").pop();
  return prog === "claude" || prog === "codex" || prog === "gemini" ? prog : null;
}

/** The command continues an earlier session, so it appends to an older log. */
export function isResumed(agent: Agent, command: string): boolean {
  const args = programWords(command).slice(1);
  if (agent === "codex") return args[0] === "resume";
  const flags = agent === "claude" ? ["-c", "--continue", "-r", "--resume"] : ["-r", "--resume"];
  return args.some((a) => flags.includes(a.split("=")[0]!));
}

export type UsageLevel = "ok" | "warn" | "critical";

/** Amber from 80%, red from 95%. */
export function usageLevel(pct: number): UsageLevel {
  return pct >= 95 ? "critical" : pct >= 80 ? "warn" : "ok";
}

export function contextPercent(u: AgentUsage): number {
  if (u.contextWindow <= 0) return 0;
  return Math.min(100, Math.round((u.contextTokens / u.contextWindow) * 100));
}

/** 950 → "950", 62_000 → "62.0k", 168_400 → "168k", 1_000_000 → "1M". */
export function formatTokens(n: number): string {
  if (n < 1000) return String(n);
  if (n < 100_000) return `${(n / 1000).toFixed(1)}k`;
  if (n < 1_000_000) return `${Math.round(n / 1000)}k`;
  const m = n / 1_000_000;
  return `${Number.isInteger(m) ? m : m.toFixed(1)}M`;
}

const cap = (w: string) => w.charAt(0).toUpperCase() + w.slice(1);

/**
 * claude-opus-5-5 → "Opus 5.5", gpt-6-astra → "GPT-6 Astra",
 * gemini-2.5-pro → "Gemini 2.5 Pro". Anything else is shown as given.
 */
export function modelLabel(model: string | null, agent: Agent): string {
  if (!model) return AGENT_NAME[agent];
  const claude = /^claude-([a-z]+)-(\d+)(?:-(\d{1,2}))?(?:\D|$)/.exec(model);
  if (claude) return `${cap(claude[1]!)} ${claude[2]}${claude[3] ? `.${claude[3]}` : ""}`;
  const gpt = /^gpt-([\d.]+)(?:-(.+))?$/.exec(model);
  if (gpt) return `GPT-${gpt[1]}${gpt[2] ? " " + gpt[2].split("-").map(cap).join(" ") : ""}`;
  const gemini = /^gemini-(.+)$/.exec(model);
  if (gemini) return `Gemini ${gemini[1]!.split("-").map(cap).join(" ")}`;
  return model;
}

/** Share of input served from the prompt cache. */
export function cacheHitPercent(u: AgentUsage): number {
  const total = u.inputTokens + u.cacheReadTokens + u.cacheWriteTokens;
  return total === 0 ? 0 : Math.round((u.cacheReadTokens / total) * 100);
}

/** 300 → "5-hour", 10080 → "Weekly", 1440 → "Daily". */
export function limitLabel(windowMinutes: number): string {
  if (windowMinutes === 10_080) return "Weekly";
  if (windowMinutes === 1_440) return "Daily";
  if (windowMinutes % 1_440 === 0) return `${windowMinutes / 1_440}-day`;
  if (windowMinutes % 60 === 0) return `${windowMinutes / 60}-hour`;
  return `${windowMinutes}-minute`;
}

/** A reset time: "2:40 PM" today, else the weekday ("Mon"). */
export function formatReset(resetsAt: number, now = new Date()): string {
  const d = new Date(resetsAt * 1000);
  if (d.toDateString() === now.toDateString())
    return d.toLocaleTimeString(undefined, { hour: "numeric", minute: "2-digit" });
  return d.toLocaleDateString(undefined, { weekday: "short" });
}
