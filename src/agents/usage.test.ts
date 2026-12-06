import { describe, expect, it } from "vitest";
import type { AgentUsage } from "@/ipc/agents";
import {
  cacheHitPercent,
  contextPercent,
  detectAgent,
  formatReset,
  formatTokens,
  isResumed,
  limitLabel,
  modelLabel,
  usageLevel,
} from "./usage";

const usage = (p: Partial<AgentUsage>): AgentUsage => ({
  sessionId: "s",
  model: null,
  contextTokens: 0,
  contextWindow: 200_000,
  inputTokens: 0,
  outputTokens: 0,
  cacheReadTokens: 0,
  cacheWriteTokens: 0,
  limits: [],
  ...p,
});

describe("agent usage", () => {
  it("detects agent command lines", () => {
    expect(detectAgent("claude")).toBe("claude");
    expect(detectAgent("FOO=1 claude -c")).toBe("claude");
    expect(detectAgent("env A=b codex --model x")).toBe("codex");
    expect(detectAgent("/opt/homebrew/bin/gemini")).toBe("gemini");
    expect(detectAgent("exec codex")).toBe("codex");
    for (const c of ["", "claudette", "echo claude", "cat codex.md", "git commit -m gemini"]) expect(detectAgent(c), c).toBe(null);
  });

  it("spots resumed sessions", () => {
    expect(isResumed("claude", "claude -c")).toBe(true);
    expect(isResumed("claude", "claude --resume=abc")).toBe(true);
    expect(isResumed("claude", "claude --model opus")).toBe(false);
    expect(isResumed("codex", "codex resume --last")).toBe(true);
    expect(isResumed("codex", "codex 'resume the work'")).toBe(false);
    expect(isResumed("gemini", "gemini --resume latest")).toBe(true);
    expect(isResumed("gemini", "gemini")).toBe(false);
  });

  it("colours by threshold", () => {
    expect(usageLevel(79)).toBe("ok");
    expect(usageLevel(80)).toBe("warn");
    expect(usageLevel(95)).toBe("critical");
  });

  it("computes percentages", () => {
    expect(contextPercent(usage({ contextTokens: 62_000 }))).toBe(31);
    expect(contextPercent(usage({ contextTokens: 300_000 }))).toBe(100);
    expect(contextPercent(usage({ contextWindow: 0 }))).toBe(0);
    expect(cacheHitPercent(usage({ inputTokens: 10, cacheReadTokens: 71, cacheWriteTokens: 19 }))).toBe(71);
  });

  it("formats tokens, models and limits", () => {
    expect(formatTokens(950)).toBe("950");
    expect(formatTokens(62_000)).toBe("62.0k");
    expect(formatTokens(168_400)).toBe("168k");
    expect(formatTokens(1_000_000)).toBe("1M");
    expect(modelLabel("claude-opus-5-5", "claude")).toBe("Opus 5.5");
    expect(modelLabel("claude-sonnet-5-5[1m]", "claude")).toBe("Sonnet 5.5");
    expect(modelLabel("claude-haiku-4-5-20251001", "claude")).toBe("Haiku 4.5");
    expect(modelLabel("gpt-6-astra", "codex")).toBe("GPT-6 Astra");
    expect(modelLabel("gpt-5.1-codex-max", "codex")).toBe("GPT-5.1 Codex Max");
    expect(modelLabel("gemini-2.5-pro", "gemini")).toBe("Gemini 2.5 Pro");
    expect(modelLabel("o4-mini", "codex")).toBe("o4-mini");
    expect(modelLabel(null, "codex")).toBe("Codex");
    expect(limitLabel(300)).toBe("5-hour");
    expect(limitLabel(10_080)).toBe("Weekly");
    expect(limitLabel(1_440)).toBe("Daily");
  });

  it("formats reset times", () => {
    const now = new Date(2026, 11, 7, 9, 0);
    const today = new Date(2026, 11, 7, 14, 40).getTime() / 1000;
    const later = new Date(2026, 11, 14, 9, 0).getTime() / 1000;
    expect(formatReset(today, now)).toMatch(/2:40/);
    expect(formatReset(later, now)).toMatch(/Mon/);
  });
});
