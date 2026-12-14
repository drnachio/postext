import { getLocale, getTranslations } from "next-intl/server";
import { abbreviate } from "@/components/brand/abbreviate";
import { version } from "postext/package.json";
import { Link } from "@/i18n/navigation";
import { Kicker } from "@/components/brand/Kicker";
import { NewTabNote } from "@/components/ui/NewTabNote";
import { getAgentFlowCopy } from "@/lib/agentFlowCopy";
import { guideSandboxHref } from "../guideHref";
import { HERO_SPREAD_BLEED } from "../HeroArt";
import { HeroArtClient } from "../HeroArtClient";
import { HeroStarter } from "../HeroStarter";

/** The cover: night in the dark theme, like the guide's; a paper spread
 *  in the light one. */
export async function HeroSection() {
  const t = await getTranslations("Hero");
  const locale = await getLocale();
  const agentFlow = getAgentFlowCopy(locale);

  return (
    <section
      aria-labelledby="hero-heading"
      className="relative isolate overflow-hidden bg-background text-foreground dark:bg-night"
    >
      <div
        aria-hidden="true"
        className="pointer-events-none absolute -end-40 -top-40 -z-10 size-[44rem] rounded-full bg-blue/14 blur-[140px] dark:bg-blue/28"
      />
      <div
        aria-hidden="true"
        className="pointer-events-none absolute -bottom-56 start-[-12rem] -z-10 size-[36rem] rounded-full bg-gold/16 blur-[140px] dark:bg-gold/12"
      />

      <div className="mx-auto grid max-w-6xl grid-cols-1 items-center gap-12 px-6 pt-12 pb-16 md:pt-16 lg:grid-cols-12 lg:gap-10 lg:pb-20 2xl:max-w-7xl 2xl:px-8 4xl:max-w-[96rem] 4xl:px-12">
        <div className="lg:col-span-6">
          <div className="flex flex-wrap items-center gap-2.5">
            <Kicker className="text-brand">{t("kicker")}</Kicker>
            <a
              href="https://www.npmjs.com/package/postext"
              target="_blank"
              rel="noopener noreferrer"
              className="relative inline-flex items-center rounded-full border border-rule-strong bg-surface px-2.5 py-0.5 font-mono text-[0.7rem] font-semibold text-foreground/90 transition-colors before:absolute before:-inset-x-1 before:-inset-y-3 before:content-[''] hover:border-brand hover:text-brand"
            >
              v{version}
              <span className="sr-only"> npm</span>
              <NewTabNote />
            </a>
          </div>
          <h1
            id="hero-heading"
            className="display hero-title mt-5 text-[clamp(1.9rem,calc((100vw_-_3rem)/8.2),2.6rem)] text-foreground dark:text-white sm:text-[3.2rem] lg:text-[3.5rem] xl:text-[3.9rem] 2xl:text-[4.1rem]"
            style={{ textWrap: "balance" }}
          >
            {t.rich("title", {
              em: (chunks) => <em className="hero-em">{chunks}</em>,
            })}
          </h1>
          <span aria-hidden="true" className="mt-6 block h-[3px] w-16 rounded-full bg-brand" />
          <p className="mt-5 max-w-xl font-body text-base leading-[1.7] text-foreground/85 italic lg:text-[1.08rem]">
            {abbreviate(t("subtitle"), locale, ["html", "pdf"])}
          </p>
          <div className="mt-8 flex flex-wrap items-center gap-3">
            <Link
              href="/docs/start-with-agents"
              className="group inline-flex min-h-11 items-center gap-2 rounded-md bg-brand px-5 py-2.5 font-sans text-sm font-semibold text-brand-contrast shadow-[0_12px_30px_-10px_var(--brand)] transition-all hover:-translate-y-0.5 hover:bg-brand-hover"
            >
              {agentFlow.hero.agentCta}
              <span aria-hidden="true" className="transition-transform group-hover:translate-x-0.5 rtl:-scale-x-100 rtl:group-hover:-translate-x-0.5">→</span>
            </Link>
            <Link
              href="/sandbox"
              className="inline-flex min-h-11 items-center rounded-md border border-rule-strong bg-background/70 px-5 py-2.5 font-sans text-sm font-semibold text-foreground transition-colors hover:border-foreground/60 hover:bg-surface"
            >
              {t("openSandbox")}
            </Link>
          </div>
          <HeroStarter copy={agentFlow.hero} />
        </div>

        {/* The column bleeds by the art's own margin so the spread's edges
            sit on the grid, flush with the navbar's button. */}
        <div className="relative lg:col-span-6" style={{ marginInline: `${-HERO_SPREAD_BLEED * 100}%` }}>
          <a
            href={guideSandboxHref(locale)}
            aria-label={t("openGuide")}
            title={t("openGuide")}
            className="block rounded-sm transition-transform hover:-translate-y-0.5 focus-visible:outline-[3px] focus-visible:outline-offset-4 focus-visible:outline-brand"
          >
            <HeroArtClient themed label={t("artAlt")} className="h-auto w-full drop-shadow-[0_24px_40px_rgba(14,16,20,0.18)] dark:drop-shadow-[0_30px_60px_rgba(0,0,0,0.5)]" />
          </a>
          <p className="kicker mt-2 text-center text-slate">{t("colophon")}</p>
        </div>
      </div>
      <div aria-hidden="true" className="tri-stripe h-1.5 w-full" />
    </section>
  );
}
