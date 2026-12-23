// Compare project opening independently of layout. The caller supplies file
// names and locales. Output is temporary, never a new reference fixture.
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
const require = createRequire(new URL('../../packages/postext-cli/package.json', import.meta.url));
const {openBundleZip, readBundle, pickBundleMeta} = await import(pathToFileURL(require.resolve('postext/bundle')).href);
const input = readFileSync(0,'utf8').trim().split('\n').map(line => JSON.parse(line));
const languages = process.argv.includes('--languages');
const trims = process.argv.includes('--trims');
const checker = trims || languages || process.argv.includes('--keys') ? await import(pathToFileURL(require.resolve('postext'))) : undefined;
if (checker && checker.activeEngineKind() !== process.env.POSTEXT_ENGINE) throw new Error('unexpected kernel');
for (const {file, request} of input) {
  const zip = file.endsWith('.postext') ? openBundleZip(readFileSync(file)) : {
    manifest: JSON.parse(readFileSync(file, 'utf8')),
    readFile: async key => new Uint8Array(readFileSync(join(dirname(file), key))),
  };
  const warnings = [];
  const start = performance.now();
  const book = await readBundle(zip.manifest, zip.readFile, {locale:request ?? undefined, onWarning:w => warnings.push(w)});
  const elapsed = performance.now() - start;
  if (trims) {
    const {sizePreset,width,height,dpi} = checker.resolvePageConfig(book.config.page);
    const trim=[checker.dimensionToPx(width,dpi),checker.dimensionToPx(height,dpi)];
    console.log(JSON.stringify({file, request, locale:book.locale, chapters:book.chapters.length, sizePreset, dpi, trim}));
    continue;
  }
  if (languages) {
    const {locale, bodyText, cjk} = book.config;
    const raw = {locale, bodyText:checker.resolveBodyTextConfig(bodyText, locale)};
    const tag = checker.documentLanguageOf(raw);
    const language = checker.shapingLanguageOf(raw) ?? '';
    const keep = checker.resolveCjkConfig(cjk, tag).wordBreak === 'keep-all';
    console.log(JSON.stringify({file, request, locale:book.locale, chapters:book.chapters.length, tag, language, keep}));
    continue;
  }
  if (checker) {
    const keys = checker.collectConfigWarnings(book.config).filter(w => w.kind === 'unknownConfigKey');
    const fields = keys.map(w => [w.path, w.value, w.suggestion ?? null, checker.formatWarning(w)]);
    console.log(JSON.stringify({file, request, locale:book.locale, chapters:book.chapters.length, fields}));
    continue;
  }
  const meta = pickBundleMeta(zip.manifest, book.locale);
  const chapters = book.chapters.map(({title,file,markdown}) => ({title,file,markdown}));
  const resourceIds = book.resources.map(r => r.id);
  console.log(JSON.stringify({file, request, elapsed, locale:book.locale, name:meta.name, chapters,
    config:book.config, resourceIds, warnings}));
}
