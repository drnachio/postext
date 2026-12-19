// The steps every book command shares: read the book, resolve its fonts,
// lay it out.

import { basename, extname, resolve } from 'node:path';
import type { MeasurementCache } from 'postext';
import { slugify } from 'postext/bundle';
import type { CommandContext } from './context';
import { resolveFonts, type FontOptions, type FontSet } from './fonts';
import { systemFontDirs } from './fonts/systemFonts';
import { loadBook, type Book } from './input';
import { withCommandOutput, withIdmlConditions } from './conditions';
import { layOut, type Layout } from './layout';

export interface Session {
  book: Book;
  fonts: FontSet;
}

/** The book a command reads: from its inputs, or the one a run of every
 *  variant read already (#1984). */
/** Where the command line looks for the faces a book does not carry:
 *  --font-dir, then the system's folders with --system-fonts (#2432). */
export function fontOptionsOf(opts: CommandContext['opts']): FontOptions {
  const systemFonts = opts.flag('system-fonts') === true;
  return {
    fontDirs: [...opts.list('font-dir'), ...(systemFonts ? systemFontDirs() : [])],
    offline: opts.flag('offline') === true,
    ...(systemFonts ? { systemFonts } : {}),
    ...(opts.string('cache-dir') ? { cacheDir: opts.string('cache-dir')! } : {}),
  };
}

export async function readBook(ctx: CommandContext): Promise<Book> {
  if (ctx.preloaded) return ctx.preloaded.book;
  return ctx.reporter.time('read', () => loadBook(ctx.inputs, ctx.opts, ctx.reporter));
}

/** The book's faces: resolved here, or once for every variant. */
export async function bookFonts(ctx: CommandContext, book: Book): Promise<FontSet> {
  if (ctx.preloaded?.fonts) return ctx.preloaded.fonts;
  const { opts, reporter } = ctx;
  const fonts = await reporter.time('fonts', () => resolveFonts(book, fontOptionsOf(opts), reporter));
  if (ctx.preloaded) ctx.preloaded.fonts = fonts;
  return fonts;
}

export async function openBook(ctx: CommandContext, loaded?: Book): Promise<Session> {
  const { reporter } = ctx;
  const book = loaded ?? await readBook(ctx);
  // A book with versions is laid out for the command's output (#1960),
  // or with every version's text marked for review (#1983).
  book.config = withCommandOutput(book.config, ctx.command, ctx.opts.flag('review-conditions') === true);
  // An IDML package holds every version, as conditional text (#1985).
  if (ctx.command === 'idml') book.config = withIdmlConditions(book.config, ctx.opts.choice('conditions', ['all', 'active'] as const) ?? 'all');
  // Override exercises.digital.keys when --exercise-keys is given on html/epub (#2292).
  if (ctx.command === 'html' || ctx.command === 'epub') {
    const exKeys = ctx.opts.choice('exercise-keys', ['embed', 'omit'] as const);
    if (exKeys) {
      book.config = {
        ...book.config,
        exercises: { ...book.config.exercises, digital: { ...book.config.exercises?.digital, keys: exKeys } },
      };
    }
  }
  reporter.data.book = { name: book.name, id: book.id, locale: book.locale, chapters: book.chapters.length };
  reporter.detail(`${book.name} (${book.locale}): ${book.chapters.length} chapters, ${book.resources.length} resources`);
  const fonts = await bookFonts(ctx, book);
  return { book, fonts };
}

export async function openAndLayOut(ctx: CommandContext, cache?: MeasurementCache, loaded?: Book): Promise<Session & { layout: Layout }> {
  const session = await openBook(ctx, loaded);
  // A book opened here from its inputs can be opened again by the layout
  // workers; one handed in already loaded cannot, unless it is a variant's
  // (its options name the variant, #1984).
  const reopens = !loaded || ctx.preloaded?.book === loaded;
  const layout = await layOut(session.book, ctx.opts, ctx.reporter, cache ?? ctx.preloaded?.cache, session.fonts, undefined, reopens ? { command: ctx.command, inputs: ctx.inputs } : undefined);
  ctx.reporter.info(`${session.book.name}: ${layout.pageCount} pages in ${layout.chapters.length} chapter${layout.chapters.length === 1 ? '' : 's'} (${Math.round(ctx.reporter.timings.layout ?? 0)} ms)`);
  return { ...session, layout };
}

/** Where an output goes when -o is not given: beside nothing, in the
 *  current folder, named after the input. */
export function defaultOutput(ctx: CommandContext, book: Book, ext: string): string {
  const input = ctx.inputs.length === 1 ? ctx.inputs[0]! : undefined;
  const base = input ? basename(resolve(input), extname(input)) : slugify(book.name) || 'book';
  return `${base}${ext}`;
}
