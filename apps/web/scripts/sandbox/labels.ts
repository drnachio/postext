/**
 * Writes the Sandbox's interface packs, one per site language but English
 * (the package's own default), into the
 * `postext-sandbox` package (#1938):
 *
 *   pnpm --filter web sandbox:labels
 *
 * Run it after adding or changing a `Sandbox` message; the labels test in
 * src/lib/sandboxLabelPacks.test.ts fails until the packs match again.
 * Run by Node's type stripping: erasable TypeScript only.
 */
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { LOCALE_INFO, type SiteLocale } from "../../src/i18n/locales.ts";
import { labelKeys, packFile, packLabels, packSource } from "../../src/lib/sandboxLabelPacks.ts";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../../../..");
const OUT = path.join(ROOT, "packages/postext-sandbox/src/i18n/locales");
const keys = labelKeys(fs.readFileSync(path.join(ROOT, "packages/postext-sandbox/src/types/labels.ts"), "utf8"));

fs.mkdirSync(OUT, { recursive: true });
let changed = 0;
// English is the package's own default (src/types/defaultLabels.ts).
const locales = (Object.keys(LOCALE_INFO) as SiteLocale[]).filter((locale) => locale !== "en");
for (const locale of locales) {
  const messages = JSON.parse(fs.readFileSync(path.join(ROOT, `apps/web/messages/${locale}.json`), "utf8"));
  const file = path.join(OUT, packFile(locale));
  const text = packSource(locale, packLabels(locale, messages, keys));
  const before = fs.existsSync(file) ? fs.readFileSync(file, "utf8") : null;
  if (before !== text) {
    fs.writeFileSync(file, text);
    changed++;
  }
}
console.log(`${keys.length} labels × ${locales.length} languages: ${changed} pack(s) written`);
