// `postext diff <base> <head>` (#1963): two builds of a book compared page
// by page: which pages changed, moved, came or went, per chapter; with
// --images the changed pages side by side (before, after, and after with
// what changed in red), with --markdown the summary a pull request shows.

import { createCanvas, type Canvas } from '@napi-rs/canvas';
import { join } from 'node:path';
import { CliError, UsageError } from '../args';
import type { CommandContext } from '../context';
import { writeOut } from '../io';
import { pageDigests } from '../layoutDigest';
import { bookPages, encode, paintOptions, paintPage, type BookPage } from '../outputs/images';
import { diffMarkdown, diffPages, type PageChange } from '../ci/pageDiff';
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

export default async function diff(ctx: CommandContext): Promise<void> {
  const { opts, reporter } = ctx;
  if (ctx.inputs.length !== 2) throw new UsageError('postext diff takes two books: the base and the head');
  const [baseInput, headInput] = ctx.inputs as [string, string];
  const base: Built = await reporter.time('base', () => openAndLayOut({ ...ctx, inputs: [baseInput] }));
  const head: Built = await reporter.time('head', () => openAndLayOut({ ...ctx, inputs: [headInput] }));
  const result = diffPages(pageDigests(base.layout.docs), pageDigests(head.layout.docs));
  reporter.data.diff = result;

  const dir = opts.string('images');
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
        shown.set(change, name);
      }
    });
    if (result.changes.length > max) reporter.info(`${result.changes.length - max} more changed pages not painted (--max-images)`);
  }

  const markdown = opts.string('summary');
  if (markdown) {
    const imageUrl = opts.string('image-url');
    const text = diffMarkdown(result, {
      ...(opts.string('title') ? { title: opts.string('title')! } : {}),
      images: (c) => {
        const name = shown.get(c);
        if (!name) return undefined;
        return imageUrl ? `![${c.kind}](${imageUrl.replace(/\/+$/, '')}/${name})` : name;
      },
    });
    await writeOut(markdown, new TextEncoder().encode(text));
    reporter.output({ kind: 'markdown', path: markdown });
  }

  const count = (kind: PageChange['kind']) => result.changes.filter((c) => c.kind === kind).length;
  reporter.info(result.changes.length === 0
    ? `no page changed (${result.pagesAfter} pages)`
    : `${result.pagesBefore} → ${result.pagesAfter} pages: ${count('changed')} changed, ${count('moved')} moved, ${count('added')} added, ${count('removed')} removed`);
  for (const c of result.changes.slice(0, opts.flag('verbose') ? Infinity : 12)) {
    const where = 'after' in c ? c.after.label : c.before.label;
    reporter.info(`  ${c.kind.padEnd(8)} p. ${where}`);
  }
  if (opts.flag('fail-on-change') && result.changes.length > 0) {
    reporter.exitCode = 3;
  }
  if (result.pagesBefore === 0 && result.pagesAfter === 0) throw new CliError('Neither book has pages');
}
