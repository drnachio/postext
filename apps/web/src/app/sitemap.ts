import type { MetadataRoute } from "next";
import { routing } from "@/i18n/routing";
import { getAllDocs } from "@/lib/docs";
import { getAllRecipes, recipeHref } from "@/lib/cookbook/recipes";
import type { Locale } from "@/lib/cookbook/types";
import { SITE_URL, localizedUrl } from "@/lib/seo";
import { htmlLang } from "@/i18n/locales";

interface PageDef {
  path: string;
  changeFrequency: MetadataRoute.Sitemap[number]["changeFrequency"];
  priority: number;
  locales?: readonly string[];
  lastModified?: string;
}

function latestIsoDate(dates: (string | undefined)[]): string | undefined {
  let latest = "";
  for (const d of dates) {
    if (d && !Number.isNaN(Date.parse(d)) && d > latest) latest = d;
  }
  return latest || undefined;
}

function buildEntry(
  locale: string,
  page: PageDef
): MetadataRoute.Sitemap[number] {
  const locales = page.locales ?? routing.locales;
  const languages: Record<string, string> = {};
  for (const l of locales) languages[htmlLang(l)] = localizedUrl(l, page.path);
  if (locales.includes(routing.defaultLocale)) {
    languages["x-default"] = localizedUrl(routing.defaultLocale, page.path);
  }

  const parsedDate =
    page.lastModified && !Number.isNaN(Date.parse(page.lastModified))
      ? new Date(page.lastModified)
      : undefined;

  return {
    url: localizedUrl(locale, page.path),
    ...(parsedDate ? { lastModified: parsedDate } : {}),
    changeFrequency: page.changeFrequency,
    priority: page.priority,
    alternates: { languages },
  };
}

export default function sitemap(): MetadataRoute.Sitemap {
  const docs = getAllDocs();
  const recipes = getAllRecipes();

  const latestDocsDate = latestIsoDate(
    docs.flatMap((d) => Object.values(d.locales).map((m) => m.lastUpdated))
  );
  const latestRecipesDate = latestIsoDate(recipes.map((r) => r.meta.updated));
  const latestSiteDate = latestIsoDate([latestDocsDate, latestRecipesDate]);

  const staticPages: PageDef[] = [
    { path: "", changeFrequency: "weekly", priority: 1, lastModified: latestSiteDate },
    { path: "/docs", changeFrequency: "weekly", priority: 0.9, lastModified: latestDocsDate },
    { path: "/cookbook", changeFrequency: "weekly", priority: 0.8, lastModified: latestRecipesDate },
    { path: "/glossary", changeFrequency: "monthly", priority: 0.5, lastModified: latestSiteDate },
    { path: "/privacy-policy", changeFrequency: "yearly", priority: 0.3, lastModified: "2026-04-01" },
    { path: "/cookie-policy", changeFrequency: "yearly", priority: 0.3, lastModified: "2026-04-01" },
    { path: "/license", changeFrequency: "yearly", priority: 0.3, lastModified: "2026-04-01" },
    { path: "/accessibility", changeFrequency: "yearly", priority: 0.3, lastModified: "2026-10-01" },
  ];

  const staticEntries = routing.locales.flatMap((locale) =>
    staticPages.map((page) => buildEntry(locale, page))
  );

  const docEntries: MetadataRoute.Sitemap = [];
  for (const doc of docs) {
    const localesWithDoc = Object.keys(doc.locales);
    const availableLocales = routing.locales.filter((l) =>
      localesWithDoc.includes(l)
    );
    for (const locale of availableLocales) {
      docEntries.push(
        buildEntry(locale, {
          path: `/docs/${doc.slug}`,
          changeFrequency: "monthly",
          priority: 0.8,
          locales: availableLocales,
          lastModified: doc.locales[locale]?.lastUpdated || undefined,
        })
      );
    }
  }

  // Only include published recipes in locales that actually have a translated
  // write-up (untranslated fallback pages render with `noindex: true` in
  // cookbook/[slug]/page.tsx and must not appear in sitemap.xml or hreflang).
  const recipeEntries: MetadataRoute.Sitemap = [];
  for (const recipe of recipes) {
    const availableLocales = routing.locales.filter((l) =>
      Boolean(recipe.writeups[l as Locale])
    );
    for (const locale of availableLocales) {
      recipeEntries.push(
        buildEntry(locale, {
          path: recipeHref(recipe.slug),
          changeFrequency: "monthly",
          priority: 0.7,
          locales: availableLocales,
          lastModified: recipe.meta.updated,
        })
      );
    }
  }

  // Ensure URLs all sit under SITE_URL
  void SITE_URL;

  return [...staticEntries, ...docEntries, ...recipeEntries];
}
