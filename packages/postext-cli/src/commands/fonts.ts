// `postext fonts <family…>` (#1963): fetch families into the font cache
// ahead of a build, every weight and style each ships (or those --weights
// names), so a container image or a CI cache can lay books out with
// --offline. A book as input fetches the faces it needs.

import { existsSync } from 'node:fs';
import { join } from 'node:path';
import { UsageError } from '../args';
import type { CommandContext } from '../context';
import { defaultCacheDir, familyMeta, slug, variantFile, download, wantedVariants } from '../fonts/fontsource';
import { loadBook } from '../input';

export default async function fonts(ctx: CommandContext): Promise<void> {
  const { opts, reporter, inputs } = ctx;
  if (inputs.length === 0) throw new UsageError('postext fonts takes family names or a book');
  const cacheRoot = opts.string('cache-dir') ?? defaultCacheDir();
  const weights = opts.string('weights')?.split(',').map((w) => Number(w.trim())).filter((w) => Number.isFinite(w));
  // A book (a .postext, a folder, Markdown): its families and the faces it asks for.
  const looksLikeBook = inputs.every((i) => existsSync(i));
  const wanted = new Map<string, { weight: number; style: 'normal' | 'italic' }[] | undefined>();
  if (looksLikeBook) {
    const book = await loadBook(inputs, opts, reporter);
    for (const [family, variants] of wantedVariants(book)) wanted.set(family, variants);
  } else {
    for (const family of inputs) wanted.set(family, undefined);
  }
  const fetched: { family: string; files: number; source?: string }[] = [];
  for (const [family, asked] of wanted) {
    const dir = join(cacheRoot, slug(family));
    const meta = await familyMeta(family, dir, false);
    if (!meta?.available) {
      reporter.warn({ kind: 'fontUnavailable', severity: looksLikeBook ? 'info' : 'error', message: `${family}: neither Google Fonts nor Fontsource has it` });
      continue;
    }
    const styles = meta.styles.length > 0 ? meta.styles : ['normal' as const];
    const ships = (meta.weights.length > 0 ? meta.weights : [400]).flatMap((weight) => styles.map((style) => ({ weight, style })));
    const variants = (asked ?? ships)
      .filter((v) => ships.some((s) => s.weight === v.weight && s.style === v.style))
      .filter((v) => !weights || weights.includes(v.weight));
    const absent = variants.filter((v) => !existsSync(join(dir, variantFile(v))));
    if (absent.length > 0) {
      reporter.info(`downloading ${family}: ${absent.length} face${absent.length === 1 ? '' : 's'} from ${meta.files ? 'Fontsource' : 'Google Fonts'}`);
      await download(family, absent, dir, meta.files);
    }
    const files = variants.filter((v) => existsSync(join(dir, variantFile(v)))).length;
    reporter.info(`${family}: ${files} face${files === 1 ? '' : 's'} in ${dir}`);
    fetched.push({ family, files, source: meta.files ? 'fontsource' : 'google' });
  }
  reporter.data.fonts = { cacheDir: cacheRoot, families: fetched };
  if (reporter.errorCount() > 0) reporter.exitCode = 1;
}
