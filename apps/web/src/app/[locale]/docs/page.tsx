import { getTranslations, setRequestLocale } from "next-intl/server";
import type { Metadata } from "next";
import { Link } from "@/i18n/navigation";
import { getAllDocs } from "@/lib/docs";
import { buildMetadata, localizedUrl, SITE_NAME, SITE_URL } from "@/lib/seo";
import { htmlLang } from "@/i18n/locales";
import { docPart, partClass, type DocPart } from "@/lib/docParts";
import { docNumbers } from "@/lib/docNumbers";
import { Kicker } from "@/components/brand/Kicker";
import { DocsLearningPaths } from "@/components/docs/DocsLearningPaths";

export async function generateMetadata({
  params,
}: {
  params: Promise<{ locale: string }>;
}): Promise<Metadata> {
  const { locale } = await params;
  const t = await getTranslations({ locale, namespace: "DocsIndex" });
  return buildMetadata({
    locale,
    path: "/docs",
    title: t("metaTitle"),
    description: t("metaDescription"),
    ogTitle: t("ogTitle"),
    ogDescription: t("ogDescription"),
  });
}

const PART_LABEL_KEY = {
  foundations: "partFoundations",
  craft: "partCraft",
  practice: "partPractice",
} as const;

/** The docs index is the book's contents page: parts headed by their
 *  colour, chapters numbered in it, a dotted leader to the reading time,
 *  and each chapter's description as the subtitle line. */
export default async function DocsIndexPage({
  params,
}: {
  params: Promise<{ locale: string }>;
}) {
  const { locale } = await params;
  setRequestLocale(locale);
  const t = await getTranslations("Docs");
  const tIndex = await getTranslations("DocsIndex");

  const docs = getAllDocs().filter((d) => d.locales[locale]);
  const numbers = docNumbers(docs, locale);
  const groups: { part: DocPart; items: { slug: string; n: string; title: string; description: string; readingTime: string; child: boolean }[] }[] = [];
  docs.forEach((doc) => {
    const meta = doc.locales[locale]!;
    const part = docPart(meta.order);
    const n = numbers.get(doc.slug)!;
    const item = { slug: doc.slug, n, title: meta.sidebarTitle, description: meta.description, readingTime: meta.readingTime, child: n.includes(".") };
    const last = groups[groups.length - 1];
    if (last && last.part.key === part.key) last.items.push(item);
    else groups.push({ part, items: [item] });
  });

  const url = localizedUrl(locale, "/docs");
  const jsonLd = [
    {
      "@context": "https://schema.org",
      "@type": "CollectionPage",
      "@id": `${url}#collection`,
      name: tIndex("metaTitle"),
      description: tIndex("metaDescription"),
      url,
      inLanguage: htmlLang(locale),
      isPartOf: { "@type": "WebSite", name: SITE_NAME, url: SITE_URL },
      mainEntity: {
        "@type": "ItemList",
        numberOfItems: docs.length,
        itemListOrder: "https://schema.org/ItemListOrderAscending",
        itemListElement: docs.map((doc, i) => ({
          "@type": "ListItem",
          position: i + 1,
          name: doc.locales[locale]!.title,
          url: localizedUrl(locale, `/docs/${doc.slug}`),
        })),
      },
    },
    {
      "@context": "https://schema.org",
      "@type": "BreadcrumbList",
      itemListElement: [
        { "@type": "ListItem", position: 1, name: SITE_NAME, item: localizedUrl(locale) },
        { "@type": "ListItem", position: 2, name: tIndex("ogTitle"), item: url },
      ],
    },
  ];

  return (
    <main id="main-content" tabIndex={-1} className="min-w-0 flex-1 py-8 lg:ps-10 lg:py-12 2xl:ps-14">
      <script
        type="application/ld+json"
        dangerouslySetInnerHTML={{ __html: JSON.stringify(jsonLd).replace(/</g, "\\u003c") }}
      />
      <div aria-hidden="true" className="tri-stripe h-1.5 w-full" />
      <Kicker className="mt-8 text-slate">{t("contentsKicker")}</Kicker>
      <h1 className="display mt-3 text-[min(2.6rem,11.4vw)] md:text-[3.4rem]">{t("contentsTitle")}</h1>
      <span aria-hidden="true" className="mt-4 block h-[3px] w-12 bg-brand" />
      <p className="mt-5 max-w-2xl font-body text-lg leading-relaxed text-foreground/85 italic">{t("contentsLead")}</p>

      <DocsLearningPaths locale={locale} />

      <div className="mt-12 max-w-4xl space-y-10">
        {groups.map(({ part, items }) => (
          <section
            key={part.key}
            className={`overflow-hidden rounded-lg border border-rule bg-background dark:bg-surface/40 ${partClass(part.color)}`}
            aria-labelledby={`part-${part.key}`}
          >
            <div className="border-b border-rule bg-surface/70 px-5 py-3.5 md:px-6">
              <h2 id={`part-${part.key}`} className="kicker flex items-center gap-3 text-(--part-ink)">
                <span aria-hidden="true" className="size-3 shrink-0 rounded-[2px] bg-(--part)" />
                <span>{t("part")} {part.number} · {t(PART_LABEL_KEY[part.key])}</span>
              </h2>
            </div>
            <ol className="divide-y divide-rule">
              {items.map((it) => (
                <li key={it.slug}>
                  {/* A page of a reference is set in under the page that opens it. */}
                  <Link
                    href={`/docs/${it.slug}`}
                    className={`group flex gap-4 px-5 transition-colors hover:bg-surface/70 md:gap-5 md:px-6 ${it.child ? "py-3 ps-9 md:ps-12" : "py-4"}`}
                  >
                    <span className="w-9 shrink-0 pt-1 text-end font-sans text-sm font-bold text-(--part-ink) tabular-nums">
                      {it.n}
                    </span>
                    <span className="min-w-0 flex-1">
                      <span className="flex items-baseline gap-3">
                        <span className={`min-w-0 font-display font-semibold tracking-[-0.01em] transition-colors group-hover:text-(--part-ink) ${it.child ? "text-lg md:text-xl" : "text-xl md:text-2xl"}`}>
                          {it.title}
                        </span>
                        <span aria-hidden="true" className="mb-1.5 min-w-8 flex-1 border-b-2 border-dotted border-rule-strong" />
                        {it.readingTime && (
                          <span className="shrink-0 font-sans text-xs font-bold text-foreground/85 tabular-nums">
                            <span className="sr-only">{t("readingTime")}: </span>
                            {it.readingTime}
                          </span>
                        )}
                      </span>
                      {it.description && (
                        <span className="mt-1 block font-body text-[0.92rem] leading-snug text-slate italic">{it.description}</span>
                      )}
                    </span>
                  </Link>
                </li>
              ))}
            </ol>
          </section>
        ))}
      </div>
    </main>
  );
}
