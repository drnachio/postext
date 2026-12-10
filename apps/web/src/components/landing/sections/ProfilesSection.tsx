import { getLocale } from "next-intl/server";
import { BookOpen, Code2, Layers, Sparkles } from "lucide-react";
import { Link } from "@/i18n/navigation";
import { Kicker } from "@/components/brand/Kicker";
import { partClass } from "@/lib/docParts";
import { getProfilesCopy, type ProfileCardCopy } from "@/lib/profilesCopy";

const ICONS: Record<ProfileCardCopy["id"], React.ComponentType<{ className?: string; "aria-hidden"?: boolean }>> = {
  publishers: Layers,
  authors: BookOpen,
  developers: Code2,
  ai: Sparkles,
};

/** Didactic "Who is Postext for?" grid: shows every visitor profile how
 *  Postext solves their real publishing or engineering problem and gives
 *  them an immediate, guided starting point. */
export async function ProfilesSection() {
  const locale = await getLocale();
  const copy = getProfilesCopy(locale);

  return (
    <section
      aria-labelledby="profiles-heading"
      className="relative border-y border-rule bg-surface/60 py-16 md:py-22"
    >
      <div className="mx-auto max-w-6xl px-6 2xl:max-w-7xl 2xl:px-8 4xl:max-w-[96rem] 4xl:px-12">
        <div className="grid grid-cols-1 items-end gap-6 md:grid-cols-12">
          <div className="md:col-span-7">
            <Kicker className="text-brand">{copy.eyebrow}</Kicker>
            <span aria-hidden="true" className="mt-3 block h-[3px] w-12 bg-brand" />
            <h2
              id="profiles-heading"
              className="display mt-5 text-[2.1rem] text-foreground md:text-[2.9rem] 2xl:text-[3.2rem]"
              style={{ textWrap: "balance" }}
            >
              {copy.title}
            </h2>
          </div>
          <p className="font-body text-base leading-relaxed text-foreground/85 italic md:col-span-5 md:text-lg">
            {copy.lead}
          </p>
        </div>

        <ol className="mt-12 grid grid-cols-1 gap-6 md:grid-cols-2">
          {copy.cards.map((card, idx) => {
            const Icon = ICONS[card.id];
            return (
              <li
                key={card.id}
                className={`reveal flex flex-col overflow-hidden rounded-lg border border-rule bg-background shadow-[0_14px_34px_-26px_rgba(14,16,20,0.4)] transition-[border-color,transform,box-shadow] duration-300 hover:-translate-y-0.5 hover:border-(--part) dark:bg-elevated dark:shadow-[0_18px_40px_-24px_rgba(0,0,0,0.65)] ${partClass(card.color)}`}
              >
                <div className="flex flex-1 flex-col p-6 md:p-7">
                  <div className="flex items-center justify-between gap-3">
                    <span className="inline-flex items-center gap-2 font-sans text-[0.72rem] font-bold tracking-[0.14em] text-(--part-ink) uppercase">
                      <Icon className="size-4 shrink-0" aria-hidden />
                      {card.badge}
                    </span>
                    <span
                      aria-hidden="true"
                      className="font-mono text-xs font-semibold text-slate tabular-nums"
                    >
                      0{idx + 1}
                    </span>
                  </div>

                  <h3 className="mt-3.5 font-head text-xl font-bold tracking-[-0.015em] text-foreground md:text-[1.35rem]">
                    {card.title}
                  </h3>

                  <p className="mt-2.5 font-body text-[0.95rem] leading-[1.7] text-foreground/85">
                    {card.pitch}
                  </p>

                  <ul className="mt-5 space-y-2 border-t border-rule pt-4 font-sans text-[0.84rem] leading-snug text-foreground/90">
                    {card.highlights.map((item) => (
                      <li key={item} className="flex items-start gap-2.5">
                        <span
                          aria-hidden="true"
                          className="mt-1.5 size-1.5 shrink-0 rounded-full bg-(--part)"
                        />
                        <span>{item}</span>
                      </li>
                    ))}
                  </ul>

                  <div className="mt-auto flex flex-wrap items-center gap-x-5 gap-y-2 pt-6">
                    <Link
                      href={card.href}
                      className="group inline-flex min-h-11 items-center gap-2 rounded-md border border-(--part) bg-(--part) px-4 py-2 font-sans text-xs font-bold tracking-[0.06em] text-(--part-on) transition-opacity hover:opacity-90"
                    >
                      {card.ctaLabel}
                      <span
                        aria-hidden="true"
                        className="inline-block transition-transform group-hover:translate-x-0.5 rtl:-scale-x-100 rtl:group-hover:-translate-x-0.5"
                      >
                        →
                      </span>
                    </Link>
                    <Link
                      href={card.secondaryHref}
                      className="inline-flex min-h-11 items-center font-sans text-xs font-semibold text-(--part-ink) underline decoration-current/40 underline-offset-4 transition-colors hover:decoration-current"
                    >
                      {card.secondaryLabel}
                    </Link>
                  </div>
                </div>
              </li>
            );
          })}
        </ol>
      </div>
    </section>
  );
}
