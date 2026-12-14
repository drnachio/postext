"use client";

import { useCallback, useId, useState } from "react";
import { Check, Copy, Sparkles, Terminal } from "lucide-react";
import type { HeroAgentCopy } from "@/lib/agentFlowCopy";
import { InstallChip } from "./InstallChip";

export function HeroStarter({ copy }: { copy: HeroAgentCopy }) {
  const [mode, setMode] = useState<"agent" | "dev">("agent");
  const [copied, setCopied] = useState(false);
  const baseId = useId();
  const agentTabId = `${baseId}-agent-tab`;
  const devTabId = `${baseId}-dev-tab`;
  const agentPanelId = `${baseId}-agent-panel`;
  const devPanelId = `${baseId}-dev-panel`;

  const copyPrompt = useCallback(async () => {
    await navigator.clipboard.writeText(copy.agentPrompt);
    setCopied(true);
    setTimeout(() => setCopied(false), 2000);
  }, [copy.agentPrompt]);

  return (
    <div className="mt-6 max-w-xl">
      <div
        role="tablist"
        aria-label={copy.tablistLabel}
        className="inline-flex rounded-md border border-rule bg-surface p-0.5 font-sans text-xs font-semibold"
      >
        <button
          id={agentTabId}
          type="button"
          role="tab"
          aria-selected={mode === "agent"}
          aria-controls={agentPanelId}
          onClick={() => setMode("agent")}
          className={`inline-flex min-h-9 items-center gap-1.5 rounded-[5px] px-3 py-1.5 transition-colors ${
            mode === "agent"
              ? "bg-background text-foreground shadow-xs dark:bg-elevated"
              : "text-slate hover:text-foreground"
          }`}
        >
          <Sparkles className="size-3.5 text-brand" aria-hidden="true" />
          <span>{copy.agentTab}</span>
        </button>
        <button
          id={devTabId}
          type="button"
          role="tab"
          aria-selected={mode === "dev"}
          aria-controls={devPanelId}
          onClick={() => setMode("dev")}
          className={`inline-flex min-h-9 items-center gap-1.5 rounded-[5px] px-3 py-1.5 transition-colors ${
            mode === "dev"
              ? "bg-background text-foreground shadow-xs dark:bg-elevated"
              : "text-slate hover:text-foreground"
          }`}
        >
          <Terminal className="size-3.5 text-slate" aria-hidden="true" />
          <span>{copy.devTab}</span>
        </button>
      </div>

      {mode === "agent" ? (
        <div
          id={agentPanelId}
          role="tabpanel"
          aria-labelledby={agentTabId}
          className="mt-3"
        >
          <button
            type="button"
            onClick={copyPrompt}
            aria-label={copied ? copy.copiedPromptLabel : copy.copyPromptLabel}
            className="group flex w-full items-center justify-between gap-3 rounded-md border border-rule bg-elevated px-4 py-2.5 text-start font-body text-[0.9rem] leading-snug text-foreground/95 transition-colors hover:border-brand/60"
          >
            <span className="italic">“{copy.agentPrompt}”</span>
            <span className="shrink-0 text-slate transition-colors group-hover:text-brand">
              {copied ? <Check className="size-4 text-brand" aria-hidden="true" /> : <Copy className="size-4" aria-hidden="true" />}
            </span>
          </button>
          <p className="mt-2 font-sans text-xs leading-relaxed text-slate">
            {copy.agentHint}
          </p>
        </div>
      ) : (
        <div
          id={devPanelId}
          role="tabpanel"
          aria-labelledby={devTabId}
          className="mt-3 flex flex-wrap items-center gap-x-4 gap-y-2"
        >
          <InstallChip />
          <a
            href="#install"
            className="inline-flex min-h-10 items-center font-sans text-xs font-semibold text-brand underline decoration-brand/40 underline-offset-4 transition-colors hover:decoration-brand"
          >
            {copy.devJump}
            <span aria-hidden="true" className="ms-1 inline-block rtl:-scale-x-100">→</span>
          </a>
        </div>
      )}
    </div>
  );
}
