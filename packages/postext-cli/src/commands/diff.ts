// `postext diff <base> <head>` (#1963): two builds of a book compared page
// by page: which pages changed, moved, came or went, per chapter; with
// --images the changed pages side by side (before, after, and after with
// what changed in red), with --markdown the summary a pull request shows.

import { createCanvas, type Canvas } from '@napi-rs/canvas';
import { join } from 'node:path';
import { createMeasurementCache } from 'postext';
import { CliError, Options, UsageError } from '../args';
import { applyConditionOptions } from '../conditions';
import type { CommandContext, Preloaded } from '../context';
import type { FontSet } from '../fonts';
import { loadBook, type Book } from '../input';
import { asksForVariants, chosenVariants } from '../variants/plan';
import { writeOut } from '../io';
import { pageDigests } from '../layoutDigest';
import { bookPages, encode, paintOptions, paintPage, type BookPage } from '../outputs/images';
import { diffMarkdown, diffPages, type PageChange, type PageDiff } from '../ci/pageDiff';
import { postReviewNote, REVIEW_HOSTS, type ReviewHost } from '../ci/reviewNote';
import { openAndLayOut, type Session } from '../session';
import type { Layout } from '../layout';

type Built = Session & { layout: Layout };

const GAP = 24;

/** before | after | after with the pixels that differ from before in red. */
function sideBySide(before: Canvas | undefined, after: Canvas | undefined): Canvas {
  const w = Math.max(before?.width ?? 0, after?.width ?? 0);
  const h = Math.max(before?.height ?? 0, after?.height ?? 0);
  const overlay = before && after && before.width === after.width && before.height === after.height;
  const cols = overlay ? 3 : 2;
  const out = createCanvas(cols * w + (cols - 1) * GAP, h);
  const ctx = out.getContext('2d');
  ctx.fillStyle = '#d9d9d9';
  ctx.fillRect(0, 0, out.width, out.height);
  if (before) ctx.drawImage(before, 0, 0);
  if (after) ctx.drawImage(after, w + GAP, 0);
  if (overlay) {
    const a = before.getContext('2d').getImageData(0, 0, w, h);
    const b = after.getContext('2d').getImageData(0, 0, w, h);
    const d = ctx.createImageData(w, h);
    for (let k = 0; k < d.data.length; k += 4) {
      const same = Math.abs(a.data[k]! - b.data[k]!) + Math.abs(a.data[k + 1]! - b.data[k + 1]!) + Math.abs(a.data[k + 2]! - b.data[k + 2]!) < 24;
      if (same) {
        // Unchanged: the page, faded.
        d.data[k] = 255 - (255 - b.data[k]!) * 0.25;
        d.data[k + 1] = 255 - (255 - b.data[k + 1]!) * 0.25;
        d.data[k + 2] = 255 - (255 - b.data[k + 2]!) * 0.25;
      } else {
        d.data[k] = 220; d.data[k + 1] = 38; d.data[k + 2] = 38;
      }
      d.data[k + 3] = 255;
    }
    ctx.putImageData(d, 2 * (w + GAP), 0);
  }
  return out;
}

/** The pages of `head` against those of `base`: the changes, the changed
 *  pages painted into `root` (when given; in its folder `sub`), the
 *  summary's Markdown. */
async function compare(ctx: CommandContext, base: Built, head: Built, root: string | undefined, title: string | undefined, sub?: string): Promise<{ result: PageDiff; markdown: string }> {
  const dir = root && sub ? join(root, sub) : root;
  const { opts, reporter } = ctx;
  const result = diffPages(pageDigests(base.layout.docs), pageDigests(head.layout.docs));
  const shown = new Map<PageChange, string>();
  if (dir) {
    const max = opts.number('max-images', 40);
    if (max < 0) throw new UsageError('--max-images is 0 or more');
    const options = { ...paintOptions(opts, 'x.png'), dpi: opts.number('dpi', 72) };
    const basePages = bookPages(base.layout);
    const headPages = bookPages(head.layout);
    const pageAt = (pages: BookPage[], position: number) => pages[position - 1];
    await reporter.time('images', async () => {
      for (const change of result.changes.slice(0, max)) {
        const b = 'before' in change ? pageAt(basePages, change.before.position) : undefined;
        const a = 'after' in change ? pageAt(headPages, change.after.position) : undefined;
        const before = b ? await paintPage(base.book, b, options, reporter) : undefined;
        const after = a ? await paintPage(head.book, a, options, reporter) : undefined;
        const p = 'after' in change ? change.after : change.before;
        const name = `page-${String(p.position).padStart(3, '0')}-${change.kind}.${options.format === 'jpeg' ? 'jpg' : options.format}`;
        const bytes = await encode(sideBySide(before, after), options);
        await writeOut(join(dir, name), bytes);
        reporter.output({ kind: 'image', path: join(dir, name), bytes: bytes.byteLength });
        shown.set(change, sub ? `${sub}/${name}` : name);
      }
    });
    if (result.changes.length > max) reporter.info(`${result.changes.length - max} more changed pages not painted (--max-images)`);
  }
  const imageUrl = opts.string('image-url');
  const markdown = diffMarkdown(result, {
    ...(title ? { title } : {}),
    images: (c) => {
      const name = shown.get(c);
      if (!name) return undefined;
      return imageUrl ? `![${c.kind}](${imageUrl.replace(/\/+$/, '')}/${name})` : name;
    },
  });
  return { result, markdown };
}

function report(ctx: CommandContext, result: PageDiff, prefix: string): void {
  const { opts, reporter } = ctx;
  const count = (kind: PageChange['kind']) => result.changes.filter((c) => c.kind === kind).length;
  reporter.info(prefix + (result.changes.length === 0
    ? `no page changed (${result.pagesAfter} pages)`
    : `${result.pagesBefore} → ${result.pagesAfter} pages: ${count('changed')} changed, ${count('moved')} moved, ${count('added')} added, ${count('removed')} removed`));
  for (const c of result.changes.slice(0, opts.flag('verbose') ? Infinity : 12)) {
    const where = 'after' in c ? c.after.label : c.before.label;
    reporter.info(`  ${c.kind.padEnd(8)} p. ${where}`);
  }
}

/** `--comment <host>` (#2000): the summary as one note on the merge or
 *  pull request the CI job runs for, edited in place by later runs. A
 *  note that cannot be sent is a warning: the diff itself stands. */
async function comment(ctx: CommandContext, markdown: string, changed: boolean): Promise<void> {
  const { opts, reporter } = ctx;
  const host = opts.string('comment') as ReviewHost | undefined;
  if (!host) return;
  const artifactsUrl = opts.string('artifacts-url');
  try {
    const result = await postReviewNote(host, markdown, { changed, ...(artifactsUrl ? { artifactsUrl } : {}) });
    reporter.data.comment = result;
    if (result.action === 'skipped') reporter.info(`no ${host} note: ${result.reason}`);
    else reporter.info(`${result.action} the ${host} note`);
  } catch (err) {
    reporter.warn({ kind: 'diff.commentFailed', severity: 'warning', message: `The ${host} note was not sent: ${(err as Error).message}`, data: { host } });
  }
}

function checkComment(ctx: CommandContext): void {
  const host = ctx.opts.string('comment');
  if (host !== undefined && !(REVIEW_HOSTS as readonly string[]).includes(host)) throw new UsageError(`--comment must be ${REVIEW_HOSTS.join(', ')} (got "${host}")`);
}

/** `--all-variants` (#1984): each variant both books declare, laid out
 *  from each, compared; the images of each in a folder of its own, one
 *  summary with a section per variant. */
async function diffVariants(ctx: CommandContext, baseInput: string, headInput: string): Promise<PageDiff[]> {
  const { opts, reporter } = ctx;
  if (opts.has('variant')) throw new UsageError('--variant compares one version; --all-variants and --variants compare several: say one of them');
  const plain = new Options(Object.fromEntries(Object.entries(opts.values).filter(([k]) => k !== 'when' && k !== 'var')));
  const baseBook = await reporter.time('base', () => loadBook([baseInput], plain, reporter));
  const headBook = await reporter.time('head', () => loadBook([headInput], plain, reporter));
  const variants = chosenVariants(headBook.config, opts);
  const inBase = new Set(Object.keys(baseBook.config.conditions?.variants ?? {}));
  const cache = createMeasurementCache();
  const fonts: { base?: FontSet; head?: FontSet } = {};
  const results: PageDiff[] = [];
  const sections: string[] = [];
  const data: Record<string, unknown>[] = [];
  for (const variant of variants) {
    if (!inBase.has(variant)) {
      reporter.warn({ kind: 'diff.variantNew', severity: 'info', message: `[${variant}] the base declares no variant "${variant}": not compared`, data: { variant } });
      continue;
    }
    const open = async (book: Book, input: string, side: 'base' | 'head'): Promise<Built> => {
      const config = applyConditionOptions(book.config, variant, opts.list('when'), opts.list('var'));
      const preloaded: Preloaded = { book: { ...book, config }, cache, ...(fonts[side] ? { fonts: fonts[side] } : {}) };
      const vOpts = new Options({ ...plain.values, variant, ...(opts.has('when') ? { when: opts.list('when') } : {}), ...(opts.has('var') ? { var: opts.list('var') } : {}) });
      const built = await openAndLayOut({ ...ctx, inputs: [input], opts: vOpts, preloaded });
      fonts[side] = preloaded.fonts;
      return built;
    };
    const base = await open(baseBook, baseInput, 'base');
    const head = await open(headBook, headInput, 'head');
    const { result, markdown } = await compare(ctx, base, head, opts.string('images'), `${opts.string('title') ?? 'Page changes'}: ${variant}`, variant);
    report(ctx, result, `${variant}: `);
    results.push(result);
    sections.push(markdown);
    data.push({ variant, diff: result });
  }
  reporter.data.variants = data;
  const markdown = opts.string('summary');
  if (markdown) {
    await writeOut(markdown, new TextEncoder().encode(sections.join('\n')));
    reporter.output({ kind: 'markdown', path: markdown });
  }
  if (sections.length > 0) await comment(ctx, sections.join('\n'), results.some((r) => r.changes.length > 0));
  return results;
}

export default async function diff(ctx: CommandContext): Promise<void> {
  const { opts, reporter } = ctx;
  if (ctx.inputs.length !== 2) throw new UsageError('postext diff takes two books: the base and the head');
  const [baseInput, headInput] = ctx.inputs as [string, string];
  checkComment(ctx);
  if (asksForVariants(opts)) {
    const results = await diffVariants(ctx, baseInput, headInput);
    if (opts.flag('fail-on-change') && results.some((r) => r.changes.length > 0)) reporter.exitCode = 3;
    if (results.length > 0 && results.every((r) => r.pagesBefore === 0 && r.pagesAfter === 0)) throw new CliError('Neither book has pages');
    return;
  }
  const base: Built = await reporter.time('base', () => openAndLayOut({ ...ctx, inputs: [baseInput] }));
  const head: Built = await reporter.time('head', () => openAndLayOut({ ...ctx, inputs: [headInput] }));
  const { result, markdown } = await compare(ctx, base, head, opts.string('images'), opts.string('title'));
  reporter.data.diff = result;
  const summary = opts.string('summary');
  if (summary) {
    await writeOut(summary, new TextEncoder().encode(markdown));
    reporter.output({ kind: 'markdown', path: summary });
  }
  report(ctx, result, '');
  await comment(ctx, markdown, result.changes.length > 0);
  if (opts.flag('fail-on-change') && result.changes.length > 0) {
    reporter.exitCode = 3;
  }
  if (result.pagesBefore === 0 && result.pagesAfter === 0) throw new CliError('Neither book has pages');
}
