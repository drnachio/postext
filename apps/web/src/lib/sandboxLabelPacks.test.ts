import fs from "node:fs";
import path from "node:path";
import { describe, expect, it } from "vitest";
import { LOCALE_INFO, type SiteLocale } from "@/i18n/locales";
import { labelKeys, packFile, packLabels, packSource, packTag } from "./sandboxLabelPacks";

// The Sandbox's interface packs in `postext-sandbox` (#1938) are the site's
// own `Sandbox` messages. When one of these fails, run
//   pnpm --filter web sandbox:labels
// and commit the packs it rewrites.

const root = path.resolve(__dirname, "../../../..");
const packs = path.join(root, "packages/postext-sandbox/src/i18n/locales");
const keys = labelKeys(fs.readFileSync(path.join(root, "packages/postext-sandbox/src/types/labels.ts"), "utf8"));
const locales = (Object.keys(LOCALE_INFO) as SiteLocale[]).filter((l) => l !== "en");

describe("Sandbox label packs (#1938)", () => {
  it("cover every label", () => expect(keys.length).toBeGreaterThan(1900));

  for (const locale of locales) {
    it(`${packTag(locale)} matches messages/${locale}.json`, () => {
      const messages = JSON.parse(fs.readFileSync(path.join(root, `apps/web/messages/${locale}.json`), "utf8"));
      const file = path.join(packs, packFile(locale));
      const expected = packSource(locale, packLabels(locale, messages, keys));
      const actual = fs.existsSync(file) ? fs.readFileSync(file, "utf8") : "";
      expect(actual === expected, `${packFile(locale)} is out of date: run pnpm --filter web sandbox:labels`).toBe(true);
    });
  }

  it("ship no pack the package does not load", () => {
    const files = fs.readdirSync(packs).sort();
    expect(files).toEqual(locales.map(packFile).sort());
    const loader = fs.readFileSync(path.join(root, "packages/postext-sandbox/src/i18n/index.ts"), "utf8");
    for (const locale of locales) expect(loader).toContain(`import('./locales/${packTag(locale)}.js')`);
    const manifest = JSON.parse(fs.readFileSync(path.join(root, "packages/postext-sandbox/package.json"), "utf8"));
    for (const locale of locales) expect(Object.keys(manifest.exports)).toContain(`./labels/${packTag(locale)}`);
  });
});
