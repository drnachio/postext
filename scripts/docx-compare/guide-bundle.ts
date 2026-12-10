// The built-in guide as a single-locale .postext book for docx-compare (#1399):
// extracts one edition from the canonical `apps/web/public/bundles/postext-guide.postext`
// bundle (all 12 editions live in that single file).
//   bun scripts/docx-compare/guide-bundle.ts <locale> <out.postext>

import { copyFileSync } from 'node:fs';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '../..');
const BUNDLE = join(ROOT, 'apps/web/public/bundles/postext-guide.postext');
const [locale = 'en', out = `guide-${locale}.postext`] = process.argv.slice(2);
copyFileSync(BUNDLE, out);
console.log(`guide-bundle: copied 12-language bundle to ${out} (use -l ${locale})`);
