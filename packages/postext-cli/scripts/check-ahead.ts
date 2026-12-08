// The edited paragraph laid out ahead of the build (#1792), checked on
// whole books: keys are typed into paragraphs of each chapter (letters, a
// space, Backspace), each laid out ahead (`createLayoutAhead`) and then
// built, and the two documents are compared.
//
//   bun scripts/check-ahead.ts [--editing] [--levers] [--verse] [--chapters 8] [--places 12] [--budget ms] [--locale L] <book>...
//
// At each place the letters are followed by Enter and the Backspace that
// joins the two paragraphs again (#1843), counted apart: laid out in their
// column, or by a build of the whole chapter when it fits the budget
// (`--budget`, the engine's own by default; a large one checks every whole
// build). Before each of the two, and before the first letter at a place,
// the caret's paragraph is readied, as the page editor does when it is
// idle after a layout. A letter its paragraph cannot take in place (a line
// more or fewer, a lever, a column) is laid out by the same whole build
// when it fits (#1846), counted apart from the letters laid out in their
// paragraph.
// `AHEAD_DUMP=<folder>` writes there the text and the key of each forecast
// that differs from the build, to lay it out again alone.
//
// `--levers`: the keys go only into paragraphs column balancing set a line
// longer or shorter (#1824), which are laid out ahead with that lever.
//
// `--verse`: the keys go into the lines of the poems set line by line
// (#1868), at the end of one line and at the start of the next in turn:
// Enter as a host writes it in verse (`\n\` after a line, `\` and a line
// feed before one), which leaves an empty line, two letters typed on that
// line, taken back, and the join that takes the empty line away again.
//
// With `--editing`, after the join, a forced break (`\` and a line feed,
// as Shift+Enter writes it) goes in at the place and at the end of its
// line, each taken back again (#1867), counted with Enter and the joins.
//
// With `--editing`, every chapter whose title an opener band paints also
// takes the keys that make the title long and short again (#1864, see
// `titleJoins.ts`): Backspace at the start of its first paragraph and
// Enter at the join, laid out ahead and compared with the build, and a
// caret on a line of the band at every offset of the joined title.
//
// Prints, per book: the keys laid out ahead, how many of those differ from
// the build (a forecast that was wrong: the page is painted twice), the
// keys refused by reason, with those the build then set on the same lines
// (a forecast that could have been made), and the time a forecast takes.
// Exits 1 when more than 1 % of the keys laid out ahead differ.
//
// Each build is also sent as the layout worker sends a chapter it laid out
// whole (`makeRestedPatch`) and put together as its client does: the
// document put together is compared with the one built, and the pages
// that crossed are counted.

import { buildDocument, createLayoutAhead, createMeasurementCache, type LayoutAheadRefusal, type VDTDocument } from 'postext';
import { applyDocumentPatch, makeRestedPatch, sentWhole, textChange, type SentDocument } from '../../postext/dist/worker/docPatch.js';
import { Options } from '../src/args';
import { layOut } from '../src/layout';
import { Reporter } from '../src/log';
import { openBook } from '../src/session';
import { checkTitleJoins } from './titleJoins';

process.env.DISABLE_SYSTEM_FONTS_LOAD = '1';
await import('../src/env');

const args = process.argv.slice(2);
const flag = (name: string, fallback: number): number => {
  const i = args.indexOf(name);
  if (i < 0) return fallback;
  const value = Number(args[i + 1]);
  args.splice(i, 2);
  return value;
};
const editing = args.includes('--editing');
if (editing) args.splice(args.indexOf('--editing'), 1);
const leversOnly = args.includes('--levers');
if (leversOnly) args.splice(args.indexOf('--levers'), 1);
const chaptersWanted = flag('--chapters', 8);
const places = flag('--places', 12);
const budget = flag('--budget', NaN);
const localeAt = args.indexOf('--locale');
const locale = localeAt < 0 ? undefined : args.splice(localeAt, 2)[1];
const verseOnly = args.includes('--verse');
if (verseOnly) args.splice(args.indexOf('--verse'), 1);
const verbose = args.includes('--verbose');
if (verbose) args.splice(args.indexOf('--verbose'), 1);
const books = args;

const PARAGRAPH_LINE = /^[\p{L}\p{N}«“"¿¡(>\-*]/u;
const EPS = 1e-6;

/** Where two values differ, or nothing: numbers within a millionth. */
function difference(a: unknown, b: unknown, at = ''): string | undefined {
  if (a === b) return undefined;
  if (typeof a === 'number' && typeof b === 'number') return Math.abs(a - b) <= EPS ? undefined : `${at}: ${a} / ${b}`;
  if (typeof a !== 'object' || typeof b !== 'object' || a === null || b === null) return `${at}: ${JSON.stringify(a)?.slice(0, 60)} / ${JSON.stringify(b)?.slice(0, 60)}`;
  if (Array.isArray(a) !== Array.isArray(b)) return `${at}: a list and a record`;
  if (Array.isArray(a)) {
    const list = b as unknown[];
    if (a.length !== list.length) return `${at}.length: ${a.length} / ${list.length}`;
    for (let i = 0; i < a.length; i++) {
      const d = difference(a[i], list[i], `${at}[${i}]`);
      if (d) return d;
    }
    return undefined;
  }
  const ao = a as Record<string, unknown>;
  const bo = b as Record<string, unknown>;
  for (const key of new Set([...Object.keys(ao), ...Object.keys(bo)])) {
    const d = difference(ao[key], bo[key], `${at}.${key}`);
    if (d) return d;
  }
  return undefined;
}

/** How the lines of the text blocks fall: a build that leaves this as it
 *  was moved nothing. */
const shapeOf = (doc: VDTDocument): string => doc.blocks.map((b) => `${b.type}:${b.pageIndex}:${b.columnIndex}:${b.lines.length}:${Math.round(b.bbox.y)}:${Math.round(b.bbox.height)}`).join('|');

/** The keys typed at one place: three letters, a space (a comma where
 *  the script has no spaces), a letter, then two of them taken back.
 *  Under `--editing`, after Enter and the join, Shift+Enter there and at
 *  `lineEnd` (the end of the place's line), each taken back (#1867). */
function* keysAt(place: number, cjk: boolean, lineEnd: number): Generator<{ start: number; end: number; text: string }> {
  let at = place;
  for (const text of cjk ? ['\u7684', '\u4e86', '\u5728', '\uff0c', '\u662f'] : ['x', 'y', 'z', ' ', 'q']) {
    yield { start: at, end: at, text };
    at += 1;
  }
  for (let k = 0; k < 2; k++) {
    yield { start: at - 1, end: at, text: '' };
    at -= 1;
  }
  // Enter, and the Backspace that joins the two paragraphs again (#1843).
  yield { start: at, end: at, text: '\n\n' };
  yield { start: at, end: at + 2, text: '' };
  if (!editing) return;
  // A forced break as a host writes it in a paragraph: `\` and a line feed.
  for (const brk of [at, lineEnd + (at - place)]) {
    yield { start: brk, end: brk, text: '\\\n' };
    yield { start: brk, end: brk + 2, text: '' };
  }
}

/** The keys typed at a line of verse (#1868): Enter, which leaves an
 *  empty line written `\` (after the line, or before it `atStart`), two
 *  letters typed on that empty line, taken back, and the join. */
function* verseKeysAt(place: number, atStart: boolean): Generator<{ start: number; end: number; text: string }> {
  yield { start: place, end: place, text: atStart ? '\\\n' : '\n\\' };
  // The empty line's caret: before its backslash.
  let at = atStart ? place : place + 1;
  for (const text of ['x', 'y']) {
    yield { start: at, end: at, text };
    at += 1;
  }
  for (let k = 0; k < 2; k++) {
    yield { start: at - 1, end: at, text: '' };
    at -= 1;
  }
  yield { start: place, end: place + 2, text: '' };
}

/** The places of the lines of verse of a chapter (#1868): the end of a
 *  line, and the start of the line after it, of every poem set line by
 *  line; a line that ends in a backslash is left out. */
function versePlaces(lines: readonly string[]): { at: number; atStart: boolean }[] {
  const out: { at: number; atStart: boolean }[] = [];
  let offset = 0;
  let poem = false;
  let after = false;
  for (const line of lines) {
    const trimmed = line.trim();
    if (!poem && /^:::verse\b/.test(trimmed) && !/layout\s*=\s*"?bayt/.test(trimmed)) poem = true;
    else if (poem && /^:::\s*$/.test(trimmed)) poem = false;
    else if (poem && trimmed !== '' && !trimmed.includes('||') && !trimmed.endsWith('\\')) {
      const lead = line.length - line.trimStart().length;
      out.push(after ? { at: offset + lead, atStart: true } : { at: offset + line.trimEnd().length, atStart: false });
      after = !after;
    }
    offset += line.length + 1;
  }
  return out;
}

/** Enter or the join: an edit that puts a line feed in or takes one out. */
const breaks = (markdown: string, edit: { start: number; end: number; text: string }): boolean => edit.text.includes('\n') || markdown.slice(edit.start, edit.end).includes('\n');

const median = (xs: number[]): number => [...xs].sort((a, b) => a - b)[Math.floor(xs.length / 2)] ?? 0;
const p95 = (xs: number[]): number => [...xs].sort((a, b) => a - b)[Math.min(xs.length - 1, Math.floor(xs.length * 0.95))] ?? 0;

async function checkBook(path: string): Promise<boolean> {
  const opts = new Options(locale ? { locale } : {});
  const reporter = new Reporter('quiet', true);
  const { book, fonts } = await openBook({ command: 'check', inputs: [path], opts, reporter });
  // One layout of the book the usual way: fonts and engines as a build has them.
  const whole = await layOut(book, opts, reporter, createMeasurementCache(), fonts);
  const withText = book.chapters.map((_, i) => i).filter((i) => whole.docs[i]!.pages.length > 0);
  const step = Math.max(1, Math.floor(withText.length / chaptersWanted));
  const chapters = withText.filter((_, k) => k % step === 0).slice(0, chaptersWanted);

  let keys = 0;
  let ahead = 0;
  /** Enter and the joins: pressed, laid out ahead, refused by reason. */
  let breakKeys = 0;
  let breaksAhead = 0;
  const breaksRefused = new Map<LayoutAheadRefusal, number>();
  const breakMs: number[] = [];
  /** Those laid out by a build of the whole chapter (`budget`). */
  let breaksWhole = 0;
  const wholeMs: number[] = [];
  /** Letters laid out by a build of the whole chapter (#1846). */
  let lettersWhole = 0;
  const letterWholeMs: number[] = [];
  let wrong = 0;
  const refused = new Map<LayoutAheadRefusal, { n: number; missed: number }>();
  const firstMs: number[] = [];
  const nextMs: number[] = [];
  const wrongs: string[] = [];
  let patched = 0;
  let pagesSent = 0;
  let pagesBuilt = 0;
  const patchMs: number[] = [];
  const content = { resources: book.resources, ...(editing ? { editing: true } : {}) };
  for (const at of chapters) {
    const cache = createMeasurementCache();
    const forecast = createLayoutAhead({ content, config: book.config, ...(Number.isNaN(budget) ? {} : { budget }) });
    let markdown = book.chapters[at]!.markdown;
    let doc = buildDocument({ ...content, markdown }, book.config, cache);
    let seq = 1;
    let sent: SentDocument = sentWhole(doc, seq);
    let held: VDTDocument = structuredClone(doc);
    const lines = markdown.split('\n');
    // A script written without spaces: the keys are its own characters.
    const cjk = (markdown.match(/[\u3400-\u9fff\u3040-\u30ff]/g)?.length ?? 0) > markdown.length / 4;
    const starts: number[] = [];
    const ends = new Map<number, number>();
    let offset = 0;
    const body = lines[0] === '---' ? lines.indexOf('---', 1) + 1 : 0;
    lines.forEach((line, i) => {
      if (i >= body && PARAGRAPH_LINE.test(line) && line.length > (cjk ? 12 : 40)) {
        const space = cjk ? Math.floor(line.length / 2) : line.indexOf(' ', Math.floor(line.length / 2));
        if (space > 0 && (!cjk || /^[\u3400-\u9fff\u3040-\u30ff]{2}$/.test(line.slice(space - 1, space + 1)))) {
          starts.push(offset + space);
          ends.set(offset + space, offset + line.trimEnd().length);
        }
      }
      offset += line.length + 1;
    });
    const verse = verseOnly ? versePlaces(lines) : [];
    const atStart = new Set(verse.filter((v) => v.atStart).map((v) => v.at));
    if (verseOnly) starts.splice(0, starts.length, ...verse.map((v) => v.at));
    const wanted = leversOnly
      ? starts.filter((place) => doc.blocks.some((b) => Boolean(b.balancing?.extraLines) && b.sourceStart !== undefined && b.sourceStart <= place && place <= (b.sourceEnd ?? -1)))
      : starts;
    const every = Math.max(1, Math.floor(wanted.length / places));
    // From the end of the chapter back, so the places before stay where they are.
    const chosen = wanted.filter((_, k) => k % every === 0).slice(0, places).reverse();
    for (const [n, place] of chosen.entries()) {
      // Every other place the host shows what was laid out ahead and types
      // on from it; else from the build. A forecast that was not the build
      // is not typed on from: the build has come and stands in its place
      // (so one wrong forecast is counted once), as it has when the keys
      // go on at another place.
      const chained = n % 2 === 1;
      let k = 0;
      let last: VDTDocument | undefined;
      for (const edit of verseOnly ? verseKeysAt(place, atStart.has(place)) : keysAt(place, cjk, ends.get(place) ?? place)) {
        keys++;
        const broke = breaks(markdown, edit);
        // Idle after the layout before: the caret's paragraph readied.
        if (broke || k === 0) forecast.edit(doc, markdown, { start: edit.start, end: edit.start, text: '' });
        const t0 = performance.now();
        const next = forecast.edit(doc, markdown, edit);
        const first = !broke && k++ === 0;
        (broke ? (next.whole ? wholeMs : breakMs) : next.whole ? letterWholeMs : first ? firstMs : nextMs).push(performance.now() - t0);
        if (!broke && next.whole) lettersWhole++;
        if (broke) {
          breakKeys++;
          if (next.whole) breaksWhole++;
          if (next.document) breaksAhead++;
          else breaksRefused.set(next.refused, (breaksRefused.get(next.refused) ?? 0) + 1);
        }
        const after = markdown.slice(0, edit.start) + edit.text + markdown.slice(edit.end);
        const built = buildDocument({ ...content, markdown: after }, book.config, cache);
        const t1 = performance.now();
        const made = makeRestedPatch(built, sent, textChange(markdown, after));
        patchMs.push(performance.now() - t1);
        const patch = structuredClone(made);
        sent = { seq: ++seq, pages: [...built.pages], blocks: [...built.blocks] };
        held = applyDocumentPatch(patch, held);
        pagesSent += patch.pages.filter((p) => typeof p !== 'number').length;
        pagesBuilt += built.pages.length;
        const inPages = new Set<unknown>(held.pages.flatMap((p) => [...p.columns.flatMap((c) => c.blocks), ...(p.floats ?? [])]));
        const apart = built.blocks.some((b, i) => built.pages.some((p) => p.columns.some((c) => c.blocks.includes(b)) || (p.floats ?? []).includes(b)) && !inPages.has(held.blocks[i]));
        if (apart || JSON.stringify(held) !== JSON.stringify(built)) {
          patched++;
          if (patched <= 2) process.stderr.write(`${book.name}, chapter ${at + 1}, at ${edit.start}: the document put together differs from the one built${apart ? ' (a block of the list is not the block of its page)' : `: ${difference(held, built)}`}\n`);
        }
        let right = false;
        if (next.document) {
          ahead++;
          const d = difference(next.document.pages, built.pages, 'pages') ?? difference(next.document.blocks, built.blocks, 'blocks') ?? (next.markdown === after ? undefined : 'markdown');
          right = d === undefined;
          if (d) {
            wrong++;
            if (process.env.AHEAD_DUMP) (await import('node:fs')).writeFileSync(`${process.env.AHEAD_DUMP}/${book.name.replace(/\W+/g, '_')}-${at}-${edit.start}.json`, JSON.stringify({ path, chapter: at, markdown, edit, chained: doc !== built }));
            if (wrongs.length < 6) wrongs.push(`chapter ${at + 1}, at ${edit.start} ${JSON.stringify(markdown.slice(edit.start - 20, edit.start))}+${JSON.stringify(edit.text)}: ${d.slice(0, 200)}`);
          }
        } else {
          const entry = refused.get(next.refused) ?? { n: 0, missed: 0 };
          entry.n++;
          if (shapeOf(built) === shapeOf(doc)) {
            entry.missed++;
            if (verbose && entry.missed <= 3) process.stderr.write(`  ${next.refused}, chapter ${at + 1}, at ${edit.start}: ${JSON.stringify(markdown.slice(edit.start - 30, edit.start + 10))}\n`);
          }
          refused.set(next.refused, entry);
        }
        doc = chained && next.document && right ? next.document : built;
        last = built;
        markdown = after;
      }
      if (last) doc = last;
    }
  }
  const share = (n: number, of: number): string => (of === 0 ? '0 %' : `${(100 * n / of).toFixed(1)} %`);
  const why = [...refused].sort((a, b) => b[1].n - a[1].n).map(([reason, { n, missed }]) => `${n} ${reason} (${missed} on the same lines)`).join(', ');
  const still = [...refused.values()].reduce((a, b) => a + b.missed, 0);
  process.stdout.write(`${book.name}: ${keys} keys in ${chapters.length} chapters; ${ahead} laid out ahead (${share(ahead, keys)}; ${share(ahead, ahead + still)} of those the build left on the same lines), ${wrong} of them differ from the build (${share(wrong, ahead)}); refused: ${why || 'none'}; a forecast takes ${median(firstMs).toFixed(1)} ms (p95 ${p95(firstMs).toFixed(1)}) at a new place, ${median(nextMs).toFixed(1)} ms (p95 ${p95(nextMs).toFixed(1)}) on the keys after\n`);
  process.stdout.write(`  letters: ${lettersWhole} laid out ahead by a build of the whole chapter (${median(letterWholeMs).toFixed(1)} ms, p95 ${p95(letterWholeMs).toFixed(1)}), the rest in their paragraph\n`);
  process.stdout.write(`  sent as it differs from the build before: ${pagesSent} pages of ${pagesBuilt} crossed (${share(pagesSent, pagesBuilt)}), ${patched} put together differing; telling the pages apart takes ${median(patchMs).toFixed(1)} ms (p95 ${p95(patchMs).toFixed(1)})\n`);
  process.stdout.write(`  Enter and the join: ${breaksAhead} of ${breakKeys} laid out ahead (${share(breaksAhead, breakKeys)}), ${breaksAhead - breaksWhole} in their column and ${breaksWhole} by a build of the whole chapter (${median(wholeMs).toFixed(1)} ms, p95 ${p95(wholeMs).toFixed(1)}); refused: ${[...breaksRefused].sort((a, b) => b[1] - a[1]).map(([r, n]) => `${n} ${r}`).join(', ') || 'none'}; a forecast in the column or a refusal takes ${median(breakMs).toFixed(1)} ms (p95 ${p95(breakMs).toFixed(1)})\n`);
  for (const line of wrongs) process.stdout.write(`  differs: ${line}\n`);
  // A title an opener band paints, made long by a join and short again
  // (#1864): in every chapter that has one.
  let titlesFailed = false;
  if (editing) {
    const titles = checkTitleJoins(book.chapters.map((c, i) => (whole.docs[i]!.pages.length > 0 ? c.markdown : '')), content, book.config, difference);
    process.stdout.write(`  titles joined to their first paragraph: ${titles.chapters} chapters with a band, ${titles.keys} keys, ${titles.ahead} laid out ahead, ${titles.differ.length} differ from the build; ${titles.carets.length} offsets of a joined title without a caret on its line\n`);
    for (const line of [...titles.differ.slice(0, 6), ...titles.carets.filter(Boolean)]) process.stdout.write(`  title: ${line}\n`);
    titlesFailed = titles.differ.length > 0 || titles.carets.length > 0;
  }
  return wrong > ahead * 0.01 || patched > 0 || titlesFailed;
}

let failed = false;
for (const path of books) if (await checkBook(path)) failed = true;
process.exit(failed ? 1 : 0);
