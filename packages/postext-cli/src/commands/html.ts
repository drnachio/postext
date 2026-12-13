import { createMeasurementCache, htmlVersionLabel } from 'postext';
import { Options, UsageError } from '../args';
import { applyConditionOptions } from '../conditions';
import type { CommandContext, Preloaded } from '../context';
import { writeHtml, type HtmlVersionLayout } from '../outputs/html';
import { bookFonts, defaultOutput, openAndLayOut, readBook } from '../session';
import { asksForVariants, chosenVariants } from '../variants/plan';

export default async function html(ctx: CommandContext): Promise<void> {
  if (ctx.opts.flag('switcher')) return htmlVersions(ctx);
  const { book, fonts, layout } = await openAndLayOut(ctx);
  await writeHtml(book, layout, fonts, ctx.opts, ctx.reporter, ctx.opts.string('out') ?? defaultOutput(ctx, book, '.html'));
}

/**
 * `--switcher` (#1986): every variant (or those of --variants) laid out on
 * its own, one after another with what was measured shared, and written
 * as one page with a version switcher. `--variant` names the version the
 * page opens with; `--when` and `--var` apply to each.
 */
async function htmlVersions(ctx: CommandContext): Promise<void> {
  const { opts, reporter } = ctx;
  if (opts.flag('review-conditions')) throw new UsageError('--switcher writes every version; --review-conditions writes one proof of them all: say one of them');
  const values = Object.fromEntries(Object.entries(opts.values).filter(([k]) => k !== 'variant' && k !== 'when' && k !== 'var'));
  const plain = new Options(values);
  const book = await readBook({ ...ctx, opts: plain });
  const declared = Object.keys(book.config.conditions?.variants ?? {});
  if (declared.length === 0) throw new UsageError('--switcher: the book declares no variants (conditions.variants)');
  const variants = asksForVariants(opts) ? chosenVariants(book.config, plain) : declared;
  const initial = opts.string('variant');
  if (initial !== undefined && !variants.includes(initial)) {
    throw new UsageError(`--variant names the version the page opens with: "${initial}" is not one of ${variants.join(', ')}`);
  }
  const shared: Preloaded = { book, cache: createMeasurementCache() };
  shared.fonts = await bookFonts({ ...ctx, opts: plain, preloaded: shared }, book);
  const versions: HtmlVersionLayout[] = [];
  for (const name of variants) {
    const config = applyConditionOptions(book.config, name, opts.list('when'), opts.list('var'));
    const preloaded: Preloaded = { ...shared, book: { ...book, config } };
    const session = await openAndLayOut({ ...ctx, opts: new Options({ ...values, variant: name }), preloaded });
    versions.push({ name, label: htmlVersionLabel(book.config.conditions, name), book: session.book, layout: session.layout });
  }
  reporter.data.versions = versions.map((v) => ({ variant: v.name, label: v.label, pages: v.layout.pageCount }));
  await writeHtml(versions[0]!.book, versions[0]!.layout, shared.fonts, opts, reporter, opts.string('out') ?? defaultOutput(ctx, book, '.html'), { versions, ...(initial ? { initial } : {}) });
}
