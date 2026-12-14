"use client";

import { useCallback, useId, useState, type ReactNode } from "react";
import { Check, Copy, Sparkles, Terminal } from "lucide-react";
import { useTranslations } from "next-intl";
import { Link } from "@/i18n/navigation";
import { Kicker } from "@/components/brand/Kicker";
import type { InstallAgentCopy } from "@/lib/agentFlowCopy";

export function InstallModeSwitcher({
  copy,
  devPanel,
}: {
  copy: InstallAgentCopy;
  devPanel: ReactNode;
}) {
  const [mode, setMode] = useState<"agent" | "dev">("agent");
  const [copied, setCopied] = useState(false);
  const tCode = useTranslations("CodeBlock");
  const baseId = useId();
  const agentTabId = `${baseId}-agent-tab`;
  const devTabId = `${baseId}-dev-tab`;
  const agentPanelId = `${baseId}-agent-panel`;
  const devPanelId = `${baseId}-dev-panel`;

  const copyPrompt = useCallback(async () => {
    await navigator.clipboard.writeText(copy.promptText);
    setCopied(true);
    setTimeout(() => setCopied(false), 2000);
  }, [copy.promptText]);

  return (
    <div>
      <div className="mb-8 flex justify-start">
        <div
          role="tablist"
          aria-label={copy.tablistLabel}
          className="inline-flex flex-wrap rounded-md border border-rule-strong bg-background/80 p-1 font-sans text-xs font-semibold dark:bg-elevated"
        >
          <button
            id={agentTabId}
            type="button"
            role="tab"
            aria-selected={mode === "agent"}
            aria-controls={agentPanelId}
            onClick={() => setMode("agent")}
            className={`inline-flex min-h-10 items-center gap-2 rounded-[5px] px-3.5 py-2 transition-colors ${
              mode === "agent"
                ? "bg-brand text-brand-contrast shadow-xs"
                : "text-foreground/80 hover:text-foreground"
            }`}
          >
            <Sparkles className="size-3.5 shrink-0" aria-hidden="true" />
            <span>{copy.agentTab}</span>
          </button>
          <button
            id={devTabId}
            type="button"
            role="tab"
            aria-selected={mode === "dev"}
            aria-controls={devPanelId}
            onClick={() => setMode("dev")}
            className={`inline-flex min-h-10 items-center gap-2 rounded-[5px] px-3.5 py-2 transition-colors ${
              mode === "dev"
                ? "bg-brand text-brand-contrast shadow-xs"
                : "text-foreground/80 hover:text-foreground"
            }`}
          >
            <Terminal className="size-3.5 shrink-0" aria-hidden="true" />
            <span>{copy.devTab}</span>
          </button>
        </div>
      </div>

      {mode === "agent" ? (
        <div
          id={agentPanelId}
          role="tabpanel"
          aria-labelledby={agentTabId}
          className="grid grid-cols-1 gap-10 md:grid-cols-12 md:gap-10"
        >
          <div className="md:col-span-5">
            <Kicker className="text-brand">{copy.agentEyebrow}</Kicker>
            <span aria-hidden="true" className="mt-3 block h-[3px] w-12 rounded-full bg-brand" />
            <h2
              id="install-heading"
              className="display mt-5 text-[2.2rem] text-foreground md:text-[3rem] dark:text-white"
              style={{ textWrap: "balance" }}
            >
              {copy.agentTitle}
            </h2>
            <p className="mt-5 font-body text-base leading-relaxed text-foreground/85 italic md:text-lg">
              {copy.agentLead}
            </p>
            <ul className="mt-6 space-y-2.5 font-sans text-sm leading-snug text-foreground/90">
              {copy.agentBullets.map((item) => (
                <li key={item} className="flex items-start gap-2.5">
                  <span aria-hidden="true" className="mt-1.5 size-1.5 shrink-0 rounded-full bg-brand" />
                  <span>{item}</span>
                </li>
              ))}
            </ul>
            <div className="mt-8 flex flex-wrap gap-3">
              <Link
                href="/docs/start-with-agents"
                className="inline-flex min-h-11 items-center rounded-md bg-brand px-5 py-2.5 font-sans text-sm font-semibold text-brand-contrast shadow-[0_10px_28px_-12px_var(--brand)] transition-colors hover:bg-brand-hover"
              >
                {copy.agentCta} <span aria-hidden="true" className="ms-1.5 inline-block rtl:-scale-x-100">→</span>
              </Link>
              <Link
                href="/sandbox"
                className="inline-flex min-h-11 items-center rounded-md border border-rule-strong px-5 py-2.5 font-sans text-sm font-semibold text-foreground transition-colors hover:border-foreground/60 hover:bg-foreground/5"
              >
                {copy.sandboxCta}
              </Link>
            </div>
          </div>

          <div className="md:col-span-7 md:pt-2">
            <div className="overflow-hidden rounded-lg border border-rule bg-elevated shadow-[0_24px_48px_-28px_rgba(14,16,20,0.35)]">
              <div className="flex items-center justify-between gap-2 border-b border-rule bg-surface-2/60 px-4 py-2.5">
                <div className="flex items-center gap-2">
                  <span aria-hidden="true" className="flex gap-1.5">
                    <span className="size-2 rounded-full bg-blue" />
                    <span className="size-2 rounded-full bg-gold" />
                    <span className="size-2 rounded-full bg-red" />
                  </span>
                  <span className="ms-1 font-mono text-[0.74rem] text-slate">{copy.promptFileTitle}</span>
                </div>
                <button
                  type="button"
                  onClick={copyPrompt}
                  aria-label={copied ? tCode("copiedAriaLabel") : tCode("copyAriaLabel")}
                  className="inline-flex min-h-8 items-center gap-1.5 rounded border border-rule bg-background px-2.5 py-1 font-sans text-xs font-medium text-foreground/85 transition-colors hover:border-brand hover:text-brand"
                >
                  {copied ? <Check className="size-3.5 text-brand" aria-hidden="true" /> : <Copy className="size-3.5" aria-hidden="true" />}
                  <span>{copied ? tCode("copied") : tCode("copy")}</span>
                </button>
              </div>
              <pre className="whitespace-pre-wrap p-6 font-body text-[0.98rem] leading-[1.75] text-foreground/95 md:p-7 md:text-[1.04rem]">
                {copy.promptText}
              </pre>
            </div>
          </div>
        </div>
      ) : (
        <div
          id={devPanelId}
          role="tabpanel"
          aria-labelledby={devTabId}
        >
          {devPanel}
        </div>
      )}
    </div>
  );
}
