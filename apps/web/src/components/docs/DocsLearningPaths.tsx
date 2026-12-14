import { Link } from "@/i18n/navigation";
import { Kicker } from "@/components/brand/Kicker";
import { partClass } from "@/lib/docParts";
import { getDocsLearningCopy } from "@/lib/profilesCopy";

/** Guided starting tracks at the top of the docs index so any reader
 *  (newcomer, designer, developer, or AI workflow builder) finds their
 *  first 3 chapters immediately instead of scanning 68 titles cold. */
export function DocsLearningPaths({ locale }: { locale: string }) {
  const copy = getDocsLearningCopy(locale);

  return (
    <section aria-labelledby="learning-paths-heading" className="mt-10 max-w-4xl">
      <div className="rounded-lg border border-rule bg-surface/70 p-6 md:p-7">
        <Kicker className="text-brand">{copy.eyebrow}</Kicker>
        <h2
          id="learning-paths-heading"
          className="mt-2 font-head text-2xl font-bold tracking-[-0.015em] text-foreground md:text-[1.65rem]"
        >
          {copy.title}
        </h2>
        <p className="mt-2 max-w-2xl font-body text-[0.95rem] leading-relaxed text-slate">
          {copy.lead}
        </p>

        <div className="mt-6 grid grid-cols-1 gap-4 md:grid-cols-2">
          {copy.paths.map((path) => (
            <div
              key={path.id}
              className={`relative flex flex-col overflow-hidden rounded-md border bg-background dark:bg-elevated ${
                path.featured
                  ? "border-(--part)/45 shadow-[0_14px_30px_-22px_rgba(14,16,20,0.45)] md:col-span-2"
                  : "border-rule"
              } ${partClass(path.color)}`}
            >
              {path.featured && (
                <div aria-hidden="true" className="h-1 w-full bg-(--part)" />
              )}
              <div className="flex flex-1 flex-col p-4 md:p-5">
                <span className="kicker text-[0.64rem] text-(--part-ink)">{path.audience}</span>
                <h3
                  className={`mt-1.5 font-head font-bold leading-snug text-foreground ${
                    path.featured ? "text-lg md:text-xl" : "text-base"
                  }`}
                >
                  {path.title}
                </h3>
                <p className="mt-1.5 max-w-3xl font-body text-[0.86rem] leading-relaxed text-slate">
                  {path.summary}
                </p>
                <ol
                  className={`mt-4 border-t border-rule pt-3 ${
                    path.featured
                      ? "grid grid-cols-1 gap-2 md:grid-cols-3"
                      : "space-y-1"
                  }`}
                >
                  {path.steps.map((step, i) => (
                    <li key={step.href}>
                      <Link
                        href={step.href}
                        className={`group flex min-h-10 items-center gap-2.5 rounded px-2 py-1.5 font-sans text-[0.82rem] font-medium text-foreground transition-colors hover:bg-surface hover:text-(--part-ink) ${
                          path.featured ? "border border-rule/80 bg-surface/40" : ""
                        }`}
                      >
                        <span className="flex size-5 shrink-0 items-center justify-center rounded-full border border-(--part) font-mono text-[0.68rem] font-bold text-(--part-ink)">
                          {i + 1}
                        </span>
                        <span className="flex-1">{step.label}</span>
                        <span
                          aria-hidden="true"
                          className="text-slate transition-transform group-hover:translate-x-0.5 group-hover:text-(--part-ink) rtl:-scale-x-100"
                        >
                          →
                        </span>
                      </Link>
                    </li>
                  ))}
                </ol>
              </div>
            </div>
          ))}
        </div>
      </div>
    </section>
  );
}
