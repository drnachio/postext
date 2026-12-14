import { getLocale } from "next-intl/server";
import { Copy, FilePlus2, Palette, RefreshCw, Sparkles } from "lucide-react";
import { Link } from "@/i18n/navigation";
import { Kicker } from "@/components/brand/Kicker";
import { getAgentFlowCopy, type AgentPillarCopy } from "@/lib/agentFlowCopy";

const PILLAR_ICONS: Record<
  AgentPillarCopy["id"],
  React.ComponentType<{ className?: string; "aria-hidden"?: boolean }>
> = {
  replicate: Copy,
  create: FilePlus2,
  aesthetic: Palette,
  iterate: RefreshCw,
};

/** Non-technical entry band right near the top of the home page: shows anyone
 *  starting from zero how to use Postext purely through their favorite AI
 *  agent (Claude Code, Antigravity, Codex, etc.) without touching code. */
export async function AgentStartSection() {
  const locale = await getLocale();
  const copy = getAgentFlowCopy(locale).section;

  return (
    <section
      id="start-with-agents"
      aria-labelledby="agent-start-heading"
      className="relative border-b border-rule bg-background py-16 md:py-22"
    >
      <div className="mx-auto max-w-6xl px-6 2xl:max-w-7xl 2xl:px-8 4xl:max-w-[96rem] 4xl:px-12">
        <div className="grid grid-cols-1 items-end gap-6 md:grid-cols-12">
          <div className="md:col-span-7">
            <Kicker className="text-brand">{copy.eyebrow}</Kicker>
            <span aria-hidden="true" className="mt-3 block h-[3px] w-12 bg-brand" />
            <h2
              id="agent-start-heading"
              className="display mt-5 text-[2.1rem] text-foreground md:text-[2.9rem] 2xl:text-[3.2rem]"
              style={{ textWrap: "balance" }}
            >
              {copy.title}
            </h2>
          </div>
          <div className="md:col-span-5">
            <p className="font-body text-base leading-relaxed text-foreground/85 italic md:text-lg">
              {copy.lead}
            </p>
            <p className="mt-3 inline-flex items-center gap-2 rounded-full border border-rule bg-surface px-3.5 py-1.5 font-sans text-xs font-medium text-foreground/85">
              <Sparkles className="size-3.5 shrink-0 text-brand" aria-hidden="true" />
              <span>{copy.agentsLabel}</span>
            </p>
          </div>
        </div>

        <div className="mt-12 grid grid-cols-1 gap-8 lg:grid-cols-12 lg:items-stretch">
          <ol className="grid grid-cols-1 gap-5 sm:grid-cols-2 lg:col-span-7">
            {copy.pillars.map((pillar, idx) => {
              const Icon = PILLAR_ICONS[pillar.id];
              return (
                <li
                  key={pillar.id}
                  className="reveal flex flex-col rounded-lg border border-rule bg-surface/65 p-5 shadow-[0_14px_30px_-26px_rgba(14,16,20,0.35)]"
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className="flex size-9 items-center justify-center rounded-md border border-brand/25 bg-brand/10 text-brand">
                      <Icon className="size-4" aria-hidden />
                    </span>
                    <span
                      aria-hidden="true"
                      className="font-mono text-xs font-semibold text-slate tabular-nums"
                    >
                      0{idx + 1}
                    </span>
                  </div>
                  <h3 className="mt-4 font-head text-lg font-bold tracking-[-0.01em] text-foreground">
                    {pillar.title}
                  </h3>
                  <p className="mt-2 font-body text-[0.92rem] leading-[1.68] text-foreground/85">
                    {pillar.description}
                  </p>
                </li>
              );
            })}
          </ol>

          <div className="reveal relative flex flex-col overflow-hidden rounded-lg bg-ink px-6 py-7 text-mist shadow-[0_28px_60px_-30px_rgba(14,16,20,0.6)] lg:col-span-5 dark:ring-1 dark:ring-white/10">
            <div aria-hidden="true" className="absolute inset-x-0 top-0 h-1 bg-blue" />
            <Kicker as="div" className="text-[#8ea2ff]">
              {copy.exampleEyebrow}
            </Kicker>
            <h3 className="mt-2 font-head text-xl font-bold tracking-[-0.01em] text-white">
              {copy.exampleTitle}
            </h3>
            <ol className="mt-6 flex flex-1 flex-col justify-between gap-4">
              {copy.turns.map((turn) => (
                <li
                  key={turn.step}
                  className="rounded-md border border-white/10 bg-white/[0.04] p-4"
                >
                  <span className="font-mono text-[0.7rem] font-bold tracking-[0.14em] text-[#8ea2ff] uppercase">
                    {turn.step}
                  </span>
                  <p className="mt-1.5 font-body text-[0.93rem] leading-[1.6] text-white/90">
                    {turn.text}
                  </p>
                </li>
              ))}
            </ol>
          </div>
        </div>

        <div className="mt-10 flex flex-wrap items-center gap-3.5">
          <Link
            href="/docs/start-with-agents"
            className="group inline-flex min-h-11 items-center gap-2 rounded-md bg-brand px-5 py-2.5 font-sans text-sm font-semibold text-brand-contrast shadow-[0_12px_30px_-10px_var(--brand)] transition-all hover:-translate-y-0.5 hover:bg-brand-hover"
          >
            {copy.ctaLabel}
            <span
              aria-hidden="true"
              className="inline-block transition-transform group-hover:translate-x-0.5 rtl:-scale-x-100 rtl:group-hover:-translate-x-0.5"
            >
              →
            </span>
          </Link>
          <Link
            href="/sandbox"
            className="inline-flex min-h-11 items-center rounded-md border border-rule-strong bg-background/80 px-5 py-2.5 font-sans text-sm font-semibold text-foreground transition-colors hover:border-foreground/60 hover:bg-surface"
          >
            {copy.secondaryLabel}
          </Link>
        </div>
      </div>
    </section>
  );
}
