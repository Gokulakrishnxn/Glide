// The agent usage ring at the right end of the title bar. It shows while the
// active tab runs an agent CLI (claude, codex, gemini); a click opens details.
import { useEffect, useRef, useState, type ReactNode } from "react";
import type { Agent, AgentUsage, PlanLimit } from "@/ipc/agents";
import { useTabs } from "@/state/tabs";
import { useAgentUsage } from "./usageStore";
import {
  AGENT_NAME,
  COMPACT_COMMAND,
  cacheHitPercent,
  contextPercent,
  formatReset,
  formatTokens,
  limitLabel,
  modelLabel,
  usageLevel,
  type UsageLevel,
} from "./usage";

const LEVEL_COLOR: Record<UsageLevel, string> = {
  ok: "var(--g-accent)",
  warn: "var(--g-warning)",
  critical: "var(--g-danger)",
};

/** Plan limits stay grey until they matter. */
const limitColor = (pct: number) => (pct >= 80 ? LEVEL_COLOR[usageLevel(pct)] : "var(--g-fg-muted)");

export function UsageRing() {
  const activeKey = useTabs((s) => s.activeKey);
  const entry = useAgentUsage((s) => s.byTab[activeKey]);
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);

  // Close on Esc, a click elsewhere, or when the agent goes away.
  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    const onDown = (e: MouseEvent) => !root.current?.contains(e.target as Node) && setOpen(false);
    window.addEventListener("keydown", onKey);
    window.addEventListener("mousedown", onDown);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("mousedown", onDown);
    };
  }, [open]);
  useEffect(() => {
    if (!entry?.usage) setOpen(false);
  }, [entry?.usage]);

  if (!entry) return null;
  const { agent, usage: u } = entry;
  const name = AGENT_NAME[agent];
  const pct = u ? contextPercent(u) : 0;
  const level = usageLevel(pct);
  const color = LEVEL_COLOR[level];
  // The tightest plan limit goes in the pill.
  const limit = u?.limits.reduce<PlanLimit | null>((a, l) => (!a || l.usedPercent > a.usedPercent ? l : a), null) ?? null;
  const limitPct = limit ? Math.round(limit.usedPercent) : 0;

  const label = u
    ? `${name} usage: ${pct} percent of the context window` +
      (limit ? `, ${limitLabel(limit.windowMinutes)} limit ${limitPct} percent` : "")
    : `${name} usage: waiting for the first response`;

  return (
    <div ref={root} className="relative mb-1 self-end">
      <button
        aria-label={label}
        aria-expanded={open}
        title={u ? `${name} · ${formatTokens(u.contextTokens)} / ${formatTokens(u.contextWindow)} tokens` : `Waiting for ${agent}…`}
        onClick={() => u && setOpen((o) => !o)}
        className="flex h-7 items-center gap-2 rounded-full border bg-surface pr-2.5 pl-1 text-[12px] text-fg transition-colors duration-100 hover:bg-surface-2"
        style={{
          borderColor: open
            ? "var(--g-accent)"
            : level === "ok"
              ? "var(--g-border)"
              : `color-mix(in srgb, ${color} 35%, var(--g-border))`,
        }}
      >
        <Ring pct={pct} color={color} size={20} stroke={2.5} />
        {u ? (
          <>
            <span className="mono" style={level === "ok" ? undefined : { color }}>
              {pct}%
            </span>
            <span className="text-fg-muted">context</span>
            {limit && (
              <>
                <span aria-hidden="true" className="h-3 w-px bg-border" />
                <Ring pct={limitPct} color={limitColor(limitPct)} size={14} stroke={3} round={false} />
                <span className="mono" style={{ color: limitColor(limitPct) }}>
                  {limitPct}%
                </span>
              </>
            )}
          </>
        ) : (
          <span className="text-fg-muted">{agent}…</span>
        )}
      </button>
      {open && u && <Details agent={agent} usage={u} pct={pct} color={color} />}
    </div>
  );
}

function Ring({
  pct,
  color,
  size,
  stroke,
  round = true,
  children,
}: {
  pct: number;
  color: string;
  size: number;
  stroke: number;
  round?: boolean;
  children?: ReactNode;
}) {
  const r = (size - stroke) / 2 - 0.5;
  const c = 2 * Math.PI * r;
  const mid = size / 2;
  return (
    <svg aria-hidden="true" viewBox={`0 0 ${size} ${size}`} width={size} height={size} className="shrink-0">
      <circle cx={mid} cy={mid} r={r} fill="none" stroke="var(--g-border)" strokeWidth={stroke} />
      {pct > 0 && (
        <circle
          cx={mid}
          cy={mid}
          r={r}
          fill="none"
          stroke={color}
          strokeWidth={stroke}
          strokeLinecap={round ? "round" : "butt"}
          strokeDasharray={`${((c * Math.min(pct, 100)) / 100).toFixed(2)} ${c.toFixed(2)}`}
          transform={`rotate(-90 ${mid} ${mid})`}
          style={{ transition: "stroke-dasharray 300ms ease-out, stroke 120ms" }}
        />
      )}
      {children}
    </svg>
  );
}

function Details({ agent, usage: u, pct, color }: { agent: Agent; usage: AgentUsage; pct: number; color: string }) {
  const free = Math.max(0, u.contextWindow - u.contextTokens);
  return (
    <div
      role="dialog"
      aria-label={`${AGENT_NAME[agent]} usage details`}
      className="absolute top-full right-0 z-50 mt-1.5 flex w-[300px] flex-col gap-3.5 rounded-[10px] border border-border bg-surface p-4 text-[12px] shadow-[0_16px_40px_rgba(0,0,0,0.45)]"
    >
      <div className="flex items-center gap-3.5">
        <Ring pct={pct} color={color} size={64} stroke={6}>
          <text
            x="32"
            y="36.5"
            textAnchor="middle"
            fill="var(--g-fg)"
            fontFamily="JetBrains Mono, monospace"
            fontSize="13"
            fontWeight="600"
          >
            {pct}%
          </text>
        </Ring>
        <div className="min-w-0">
          <div className="text-[13px] font-semibold">Context window</div>
          <div className="mono mt-0.5 truncate text-fg-muted">
            {formatTokens(u.contextTokens)} / {formatTokens(u.contextWindow)} · {modelLabel(u.model, agent)}
          </div>
        </div>
      </div>
      <div className="mono grid grid-cols-[1fr_auto] gap-x-4 gap-y-1.5">
        <span>In use</span>
        <span>{formatTokens(u.contextTokens)}</span>
        <span className="text-fg-muted">Free</span>
        <span className="text-fg-muted">{formatTokens(free)}</span>
        {pct >= 80 && (
          <span className="col-span-2" style={{ color }}>
            {pct >= 95
              ? `${AGENT_NAME[agent]} will compact the conversation soon.`
              : `Run ${COMPACT_COMMAND[agent]} to free up context.`}
          </span>
        )}
      </div>
      {u.limits.length > 0 && (
        <>
          <div className="h-px bg-border" />
          <div className="flex flex-col gap-2.5">
            {u.limits.map((l) => {
              const lp = Math.round(l.usedPercent);
              return (
                <div key={l.windowMinutes}>
                  <div className="flex justify-between">
                    <span className="text-fg-muted">{limitLabel(l.windowMinutes)} limit</span>
                    <span className="mono" style={lp >= 80 ? { color: limitColor(lp) } : undefined}>
                      {lp}%{l.resetsAt ? ` · resets ${formatReset(l.resetsAt)}` : ""}
                    </span>
                  </div>
                  <div className="mt-1.5 h-1 rounded-full bg-border">
                    <div
                      className="h-full rounded-full"
                      style={{ width: `${Math.min(lp, 100)}%`, background: limitColor(lp) }}
                    />
                  </div>
                </div>
              );
            })}
          </div>
        </>
      )}
      <div className="h-px bg-border" />
      <div className="flex flex-col gap-1.5">
        <div className="text-fg-muted">This session</div>
        <div className="mono flex justify-between">
          <span>
            ↑ {formatTokens(u.inputTokens + u.cacheReadTokens + u.cacheWriteTokens)} in · ↓ {formatTokens(u.outputTokens)} out
          </span>
          <span className="text-fg-muted">
            cache <span className="text-fg">{cacheHitPercent(u)}%</span>
          </span>
        </div>
      </div>
    </div>
  );
}
