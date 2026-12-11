import fs from "node:fs";
import path from "node:path";
import { describe, expect, it } from "vitest";
import sitemap from "@/app/sitemap";
import robots from "@/app/robots";
import { routing } from "@/i18n/routing";
import { htmlLang } from "@/i18n/locales";
import { getAllDocs } from "@/lib/docs";
import { getAllRecipes, recipeHref } from "@/lib/cookbook/recipes";
import type { Locale } from "@/lib/cookbook/types";
import { SITE_URL, buildMetadata, localizedUrl, ogLocale } from "@/lib/seo";
import {
  INDEXNOW_HOST,
  INDEXNOW_KEY,
  INDEXNOW_KEY_LOCATION,
  buildIndexNowPayloads,
} from "@/lib/indexnow";

const EXPECTED_STATIC_PATHS = [
  "",
  "/docs",
  "/cookbook",
  "/glossary",
  "/privacy-policy",
  "/cookie-policy",
  "/license",
  "/accessibility",
] as const;

describe("SEO: sitemap.xml", () => {
  const entries = sitemap();
  const urls = entries.map((e) => e.url);
  const urlSet = new Set(urls);

  it("contains zero duplicate URLs and keeps every URL under SITE_URL", () => {
    expect(urls.length).toBeGreaterThan(0);
    expect(urlSet.size).toBe(urls.length);
    for (const url of urls) {
      expect(url.startsWith(`${SITE_URL}/`), url).toBe(true);
      expect(url.endsWith("/"), url).toBe(false);
    }
  });

  it("includes every public static page across all 12 locales", () => {
    for (const locale of routing.locales) {
      for (const path of EXPECTED_STATIC_PATHS) {
        const url = localizedUrl(locale, path);
        expect(urlSet.has(url), `missing static URL ${url}`).toBe(true);
      }
    }
  });

  it("excludes noindex routes such as /sandbox", () => {
    for (const locale of routing.locales) {
      expect(urlSet.has(localizedUrl(locale, "/sandbox"))).toBe(false);
    }
  });

  it("includes every documentation page in every available locale", () => {
    const docs = getAllDocs();
    expect(docs.length).toBe(69);
    for (const doc of docs) {
      for (const locale of routing.locales) {
        if (!(locale in doc.locales)) continue;
        const url = localizedUrl(locale, `/docs/${doc.slug}`);
        expect(urlSet.has(url), `missing doc URL ${url}`).toBe(true);
      }
    }
  });

  it("includes every published cookbook recipe only in locales with an actual write-up", () => {
    const recipes = getAllRecipes();
    expect(recipes.length).toBeGreaterThan(0);
    for (const recipe of recipes) {
      for (const locale of routing.locales) {
        const url = localizedUrl(locale, recipeHref(recipe.slug));
        const hasWriteup = Boolean(recipe.writeups[locale as Locale]);
        expect(urlSet.has(url), `${url} (hasWriteup=${hasWriteup})`).toBe(hasWriteup);
      }
    }
  });

  it("emits valid lastModified dates and reciprocal hreflang + x-default alternates on every entry", () => {
    for (const entry of entries) {
      if (entry.lastModified !== undefined) {
        const date = entry.lastModified instanceof Date ? entry.lastModified : new Date(entry.lastModified);
        expect(Number.isNaN(date.getTime()), `invalid lastModified on ${entry.url}`).toBe(false);
      }
      const langs = entry.alternates?.languages as Record<string, string> | undefined;
      expect(langs, `missing alternates on ${entry.url}`).toBeDefined();
      const langValues = Object.values(langs ?? {});
      expect(langValues, `self-referencing hreflang missing on ${entry.url}`).toContain(entry.url);
      if (langs && routing.defaultLocale in langs) {
        expect(langs["x-default"]).toBe(langs[htmlLang(routing.defaultLocale)]);
      }
      // Every hreflang target must itself be an indexable URL present in the sitemap.
      for (const target of langValues) {
        expect(urlSet.has(String(target)), `hreflang target not in sitemap: ${target}`).toBe(true);
      }
    }
  });
});

describe("SEO: robots.txt", () => {
  it("allows crawling of public pages, blocks /api/, and advertises sitemap.xml", () => {
    const config = robots();
    expect(config.sitemap).toBe(`${SITE_URL}/sitemap.xml`);
    expect(config.host).toBe(SITE_URL);
    const rules = Array.isArray(config.rules) ? config.rules : [config.rules];
    expect(rules[0]?.allow).toBe("/");
    expect(rules[0]?.disallow).toContain("/api/");
  });
});

describe("SEO: buildMetadata", () => {
  it("sets canonical, reciprocal hreflang, scoped OG alternates, Twitter card, markdown alternate, and robots", () => {
    const meta = buildMetadata({
      locale: "es",
      path: "/docs/introduction",
      title: "Introducción — Postext",
      description: "Qué es Postext",
      availableLocales: ["en", "es"],
      type: "article",
      modifiedTime: "2026-10-26",
    });

    expect(meta.alternates?.canonical).toBe(`${SITE_URL}/es/docs/introduction`);
    expect(meta.alternates?.languages).toEqual({
      en: `${SITE_URL}/en/docs/introduction`,
      es: `${SITE_URL}/es/docs/introduction`,
      "x-default": `${SITE_URL}/en/docs/introduction`,
    });
    expect(meta.alternates?.types?.["text/markdown"]).toBe(`${SITE_URL}/es/docs/introduction.md`);
    expect(meta.openGraph?.locale).toBe(ogLocale("es"));
    expect(meta.openGraph?.alternateLocale).toEqual([ogLocale("en")]);
    expect(meta.twitter).toMatchObject({ card: "summary_large_image" });
    expect(meta.robots).toMatchObject({ index: true, follow: true });
  });

  it("marks noindex pages cleanly", () => {
    const meta = buildMetadata({
      locale: "en",
      path: "/sandbox",
      title: "Sandbox",
      description: "Live editor",
      noindex: true,
    });
    expect(meta.robots).toMatchObject({ index: false, follow: false });
  });
});

describe("SEO: IndexNow", () => {
  it("publishes a matching static verification key file under public/", () => {
    expect(INDEXNOW_KEY).toMatch(/^[a-f0-9]{32}$/);
    const keyFile = path.join(process.cwd(), "public", `${INDEXNOW_KEY}.txt`);
    expect(fs.existsSync(keyFile), `missing ${keyFile}`).toBe(true);
    expect(fs.readFileSync(keyFile, "utf8").trim()).toBe(INDEXNOW_KEY);
    expect(INDEXNOW_KEY_LOCATION).toBe(`${SITE_URL}/${INDEXNOW_KEY}.txt`);
  });

  it("builds deduplicated IndexNow payloads restricted to SITE_URL", () => {
    const payloads = buildIndexNowPayloads([
      `${SITE_URL}/es`,
      `${SITE_URL}/es`,
      `${SITE_URL}/en/docs/introduction`,
      "https://example.com/ignored",
    ]);
    expect(payloads).toEqual([
      {
        host: INDEXNOW_HOST,
        key: INDEXNOW_KEY,
        keyLocation: INDEXNOW_KEY_LOCATION,
        urlList: [`${SITE_URL}/es`, `${SITE_URL}/en/docs/introduction`],
      },
    ]);
  });
});
