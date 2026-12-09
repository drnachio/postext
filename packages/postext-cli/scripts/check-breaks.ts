// The forced breaks of the editing layout (`PostextContent.editing`,
// #1867), on whole books: a forced break is typed at the end and in the
// middle of every block of text, as a host writes the one Shift+Enter
// gives, and both carets are asked.
//
//   bun scripts/check-breaks.ts [--locale L] [--chapter N] [--alone] [--list] <book> [<book> …]
//
// What is typed: `\` and a line feed in a paragraph, `\` and a line feed
// and `> ` in a quotation, `\\` and a space in a heading or a list item (an
// exercise's option or pair included), which are written on one line. At
// the end the break goes after the block's last character, outside the
// marks that close it; in the middle, before the word nearest the
// middle (in text set without spaces, before its middle character).
// Verse is left out, and the items of an exercise that sets them
// rearranged or in a grid (scrambled pieces, words to find): their text
// has no line of its own for a break. In a pair to join (`- left ->
// right`) breaks are also typed at its sides' edges (#1877): at the start
// of the left side, at its end, and at the start of the right side.
//
// Each chapter is laid out twice with the option: once with a break at
// the end of every block, once with one in the middle of every block.
// `--alone` lays out a chapter once per break instead, and only that
// break typed (slower; what a host does). For each break:
// - the caret before it (the offset where it was typed) stands on the
//   line of the character before it (a break that opens a side has none);
// - the caret after it (the offset after what was typed) stands on
//   another line, later in the reading: the line the break opens; in
//   the middle, the caret after the next character is on that line too,
//   further along.
// A block a design prints in other words (a title whose band prints an
// attribute's value), and one the caret has no place in even with no break
// typed (a heading only a page's design prints, a hidden heading), are
// counted apart, not asked.
//
// `ENGINE=<path of an engine's src>` lays out and asks with that engine
// (the baseline: `git archive` of a release's `packages/postext/src`).
//
// Prints, per book, the breaks typed, at the end and in the middle, and
// how many of each fail, by block type; `--list` prints every failure.
// Exits 1 when one fails.

import type { VDTDocument } from 'postext';
import { Options } from '../src/args';
import { prepareEngines } from '../src/layout';
import { Reporter } from '../src/log';
import { openBook } from '../src/session';

process.env.DISABLE_SYSTEM_FONTS_LOAD = '1';
await import('../src/env');

const ENGINE = process.env.ENGINE;
const E = (ENGINE ? await import(`${ENGINE}/index.ts`) : await import('postext')) as typeof import('postext');
const G = (ENGINE ? await import(`${ENGINE}/geometry/index.ts`) : await import('postext/geometry')) as typeof import('postext/geometry');

const argv = process.argv.slice(2);
let locale: string | undefined;
let onlyChapter: number | undefined;
const books: string[] = [];
for (let i = 0; i < argv.length; i++) {
  if (argv[i] === '--locale') locale = argv[++i];
  else if (argv[i] === '--chapter') onlyChapter = Number(argv[++i]);
  else if (!argv[i]!.startsWith('--')) books.push(argv[i]!);
}
const alone = argv.includes('--alone');
const list = argv.includes('--list');

const TEXT = new Set(['paragraph', 'heading', 'listItem', 'blockquote']);
const CLOSERS = new Set(['*', '_', '~', '=', '+', '^']);

/** One break typed: where, what, in which block. */
interface Typed {
  at: number;
  text: string;
  kind: string;
  where: 'end' | 'middle' | 'edge';
  /** The break opens a side of a pair: no character before it on its
   *  line. */
  opens?: true;
  /** The offset of the character before the break, and of the one after
   *  it (in the middle), in the text before the break was typed. */
  before: number;
  next?: number;
  /** The block's own range, before the break was typed, and the offsets
   *  of its first and last characters. */
  start: number;
  end: number;
  first: number;
  last: number;
  /** The block ends in a character set whole from other text (a
   *  citation, a reference): `before` is where that text starts. */
  atom?: true;
  /** Its last two characters are typed text, side by side. */
  pair?: true;
}

type Block = ReturnType<typeof E.parseMarkdown>[number];

/** What Shift+Enter writes in `block`. */
function breakText(block: Block): string {
  return block.type === 'paragraph' ? '\\\n' : block.type === 'blockquote' ? '\\\n> ' : '\\\\ ';
}

/** Whether the character at `i` of `block`'s text is the source's own,
 *  at its place. */
function own(markdown: string, block: Block, i: number): boolean {
  const at = block.sourceMap[i];
  return at !== undefined && markdown[at] === block.text[i];
}

const REARRANGED = /^(scramble|order|sort|wordsearch|crossword|arithmetic)$/;
const WORD = /[\p{L}\p{N}]/u;
const SPACED = /[\p{Script=Latin}\p{Script=Greek}\p{Script=Cyrillic}\p{Script=Arabic}\p{Script=Hebrew}\p{Script=Armenian}\p{Script=Georgian}\p{Script=Devanagari}]/u;

/** The breaks to type in `markdown`'s blocks: at the end of each and in
 *  its middle. */
function places(markdown: string, from: number): Typed[] {
  const out: Typed[] = [];
  let fence = 0;
  // Per open container, whether it is an exercise whose items it sets
  // rearranged or in a grid (scrambled pieces, words to find): no line
  // there for a break.
  const open: boolean[] = [];
  let exercises = 0;
  for (const block of E.parseMarkdown(markdown, { editing: true })) {
    if (block.type === 'containerStart' && block.containerName && /^(toc|index|bibliography|code|math|verse|strip|page|frame)$/.test(block.containerName)) fence++;
    if (block.type === 'containerEnd' && block.containerName && /^(toc|index|bibliography|code|math|verse|strip|page|frame)$/.test(block.containerName)) fence = Math.max(0, fence - 1);
    if (block.type === 'containerStart') open.push(block.containerName === 'exercise' && REARRANGED.test(String(block.containerAttrs?.type ?? '')));
    if (block.type === 'containerEnd') open.pop();
    if (block.type === 'containerStart' && block.containerName === 'exercise') exercises++;
    if (block.type === 'containerEnd' && block.containerName === 'exercise') exercises = Math.max(0, exercises - 1);
    if (block.type === 'listItem' && open.includes(true)) continue;
    // Verse sets each of its lines as written: no break of this kind.
    if (fence > 0 || !TEXT.has(block.type) || block.verse) continue;
    const { text, sourceMap: map } = block;
    if (!map || map.length !== text.length || text.length < 2 || map[0]! < from || text.includes('\u2028')) continue;
    const last = text.length - 1;
    const pair = own(markdown, block, text.length - 1) && own(markdown, block, text.length - 2) && map[text.length - 2] === map[text.length - 1]! - 1;
    const base = { kind: block.type, text: breakText(block), start: block.sourceStart, end: block.sourceEnd, first: map[0]!, last: map[text.length - 1]!, ...(pair ? { pair: true as const } : {}) };
    // After the last character, outside the marks that close it; after a
    // note call, a citation or an index mark that ends the block, at its
    // line's end (before a heading's attributes).
    const lastAt = map[last]!;
    const lineEnd = markdown.indexOf('\n', lastAt) < 0 ? markdown.length : markdown.indexOf('\n', lastAt);
    let end: number | undefined;
    if (own(markdown, block, last)) {
      end = lastAt + 1;
      while (CLOSERS.has(markdown[end]!)) end++;
      const rest = markdown.slice(end, lineEnd).trim();
      if (rest !== '' && !(block.type === 'heading' && rest.startsWith('{'))) end = undefined;
    }
    if (end === undefined) {
      end = lineEnd;
      while (end > lastAt + 1 && /\s/.test(markdown[end - 1]!)) end--;
      const attrs = block.type === 'heading' ? /\s*\{[^{}]*\}$/.exec(markdown.slice(lastAt + 1, end)) : null;
      // A heading's attributes, not those of a mark that ends it (`:index{…}`).
      if (attrs && !/:[\w-]+$/.test(markdown.slice(lastAt + 1, lastAt + 1 + attrs.index))) end = lastAt + 1 + attrs.index;
    }
    out.push({ ...base, at: end, where: 'end', before: lastAt, ...(own(markdown, block, last) ? {} : { atom: true }) });
    // The middle: before the word nearest it, or its middle character.
    const mid = Math.floor(text.length / 2);
    const spaced = SPACED.test(text);
    let pick: number | undefined;
    for (let d = 0; d < text.length && pick === undefined; d++) {
      for (const k of [mid - d, mid + d]) {
        if (k < 1 || k >= last || pick !== undefined) continue;
        if (!own(markdown, block, k) || !own(markdown, block, k - 1) || map[k - 1]! + 1 !== map[k] || !WORD.test(text[k]!) || !WORD.test(text[k + 1] ?? '')) continue;
        // Not in inline code, where `\\` is code; nor where a pair's right
        // side begins: the break would open it.
        if ((markdown.slice(block.sourceStart, map[k]).match(/`/g)?.length ?? 0) % 2 === 1) continue;
        if (/(?:->|→|⟶)\s*$/u.test(text.slice(0, k))) continue;
        if (spaced ? text[k - 1] === ' ' : WORD.test(text[k - 1]!)) pick = k;
      }
    }
    if (pick !== undefined && map[pick + 1] === map[pick]! + 1) out.push({ ...base, at: map[pick]!, where: 'middle', before: map[pick - 1]!, next: map[pick]! });
    // A pair to join: the edges of its sides, next to the arrow and at the
    // item's start.
    const arrow = exercises > 0 && block.type === 'listItem' ? /\s*(?:->|→|⟶)\s*/u.exec(text) : null;
    if (arrow && arrow.index > 0 && arrow.index + arrow[0].length < last) {
      const l = arrow.index - 1;
      const r = arrow.index + arrow[0].length;
      const runs = (k: number) => own(markdown, block, k) && own(markdown, block, k + 1) && map[k + 1] === map[k]! + 1;
      if (runs(0)) out.push({ ...base, at: map[0]!, where: 'edge', opens: true, before: map[0]!, next: map[0]! });
      if (own(markdown, block, l)) out.push({ ...base, at: map[l]! + 1, where: 'edge', before: map[l]! });
      if (runs(r)) out.push({ ...base, at: map[r]!, where: 'edge', opens: true, before: map[r]!, next: map[r]! });
    }
  }
  return out;
}

/** `markdown` with each break of `typed` written, and each break's
 *  offsets moved by those written before it. */
function written(markdown: string, typed: readonly Typed[]): { markdown: string; typed: Typed[] } {
  const sorted = [...typed].sort((a, b) => a.at - b.at);
  let out = '';
  let from = 0;
  let shift = 0;
  const moved: Typed[] = [];
  for (const t of sorted) {
    out += markdown.slice(from, t.at) + t.text;
    from = t.at;
    moved.push({ ...t, at: t.at + shift, before: t.before + shift, ...(t.next !== undefined ? { next: t.next + shift + t.text.length } : {}) });
    shift += t.text.length;
  }
  return { markdown: out + markdown.slice(from), typed: moved };
}

interface Stop {
  page: number;
  block: string;
  /** Along the line, and across it (the line's place in the reading):
   *  where the caret starts and ends across. */
  along: number;
  across: number;
  lo: number;
  hi: number;
  upright: boolean;
}

/** Whether two carets stand on one line: in one block, across the same
 *  stretch (a caret beside a superscript is shorter, and starts lower). */
function sameLine(a: Stop, b: Stop): boolean {
  return a.page === b.page && a.block === b.block && Math.min(a.hi, b.hi) - Math.max(a.lo, b.lo) > 0.25 * Math.min(a.hi - a.lo, b.hi - b.lo);
}

function stopOf(doc: VDTDocument, offset: number, affinity?: 'upstream' | 'downstream'): Stop | undefined {
  const c = E.caretRect(doc, offset, affinity ? { affinity } : undefined);
  if (!c) return undefined;
  const upright = Math.abs(c.to.y - c.from.y) >= Math.abs(c.to.x - c.from.x);
  const [a, b] = upright ? [c.from.y, c.to.y] : [c.from.x, c.to.x];
  return { page: c.pageIndex, block: c.blockId, along: upright ? c.from.x : c.from.y, across: (a + b) / 2, lo: Math.min(a, b), hi: Math.max(a, b), upright };
}

/** Whether `later` stands on a line after `earlier`'s in the reading:
 *  a later page, a later block of the page, or further across in the
 *  direction the lines go (`down`: +1 down the page or to the right, −1
 *  to the left, as vertical lines set right to left go). */
function laterLine(earlier: Stop, later: Stop, down: 1 | -1): boolean {
  if (sameLine(later, earlier)) return false;
  if (later.page !== earlier.page) return later.page > earlier.page;
  if (later.block !== earlier.block) return true;
  return (later.across - earlier.across) * (earlier.upright ? 1 : down) > 0.5;
}

/** What is wrong with a break `t` typed into `doc`, or undefined. */
function fault(doc: VDTDocument, t: Typed, down: 1 | -1): string | undefined {
  const after = t.at + t.text.length;
  const atBreak = stopOf(doc, t.at);
  // The character before the break may begin a line: its caret there.
  const prior = stopOf(doc, t.before, 'downstream');
  if (!atBreak) return 'no caret before the break';
  if (!prior) return 'no caret before the character before the break';
  if (t.opens) return opensFault(doc, t, atBreak, down);
  // The spaces before `\\` in a heading go with the break: the caret
  // before it may stand where the space's does.
  // A citation set whole may wrap: the break then ends a later line.
  const wrapped = t.atom && prior.block === atBreak.block && laterLine(prior, atBreak, down);
  if (!sameLine(prior, atBreak) && !wrapped) return 'the caret before the break is not on the line of the character before it';
  const opened = stopOf(doc, after);
  if (!opened) return 'no caret after the break';
  if (opened.page < atBreak.page) return 'the caret after the break goes back a page';
  if (sameLine(opened, atBreak)) return 'the caret after the break stays on the line the break ends';
  if (!laterLine(atBreak, opened, down)) return 'the caret after the break goes to an earlier line';
  if (t.next !== undefined) {
    const further = stopOf(doc, t.next + 1);
    if (!further) return 'no caret after the character after the break';
    if (!sameLine(further, opened)) return 'the character after the break is not on the line the break opens';
    if (Math.abs(further.along - opened.along) < 0.01) return 'the caret after the break stands where the character after it does';
  }
  return undefined;
}

/** What is wrong with a break `t` that opens a side of a pair, or
 *  undefined: the line it opens holds the side's words, after the one the
 *  caret before it stands on. */
function opensFault(doc: VDTDocument, t: Typed, atBreak: Stop, down: 1 | -1): string | undefined {
  const opened = stopOf(doc, t.at + t.text.length);
  if (!opened) return 'no caret after the break';
  if (sameLine(opened, atBreak)) return 'the caret after the break stays on the line the break ends';
  if (!laterLine(atBreak, opened, down)) return 'the caret after the break goes to an earlier line';
  const further = stopOf(doc, t.next! + 1);
  if (!further) return 'no caret after the character after the break';
  if (!sameLine(further, opened)) return 'the character after the break is not on the line the break opens';
  return undefined;
}

/** Whether the caret has no place of its own among the characters of
 *  `t`'s block, in `doc` as written: its first and last stand at one spot
 *  (a heading only a page's design prints, as a rights page's; one whose
 *  number replaces its words), or in a block that prints nothing (a
 *  hidden heading). */
function unplaced(doc: VDTDocument, t: Typed): boolean {
  if (t.last <= t.first) return false;
  const a = stopOf(doc, t.first);
  const b = stopOf(doc, t.last);
  if (a && doc.blocks.find((x) => x.id === a.block)?.hidden) return true;
  const one = (x: Stop | undefined, y: Stop | undefined) => !x || !y || (x.page === y.page && x.block === y.block && Math.abs(x.along - y.along) < 0.01 && Math.abs(x.across - y.across) < 0.01);
  // Its first and last characters, or its last two typed ones (a heading
  // whose number replaces its words), stand at one spot.
  // Or neither stands in a block that holds it: the caret goes to the
  // text nearest it (a composed paragraph's range is its anchor: not asked).
  const home = (offset: number, at: Stop | undefined) => {
    const block = at && doc.blocks.find((x) => x.id === at.block);
    return !block || block.sourceStart === undefined || block.sourceEnd === undefined || block.sourceStart === block.sourceEnd || (block.sourceStart <= offset && offset <= block.sourceEnd);
  };
  return one(a, b) || (!!t.pair && one(stopOf(doc, t.last - 1), b)) || (!home(t.first, a) && !home(t.last, b));
}

/** The ranges of the headings a design prints in other words. */
function otherWords(doc: VDTDocument): Array<{ start: number; end: number }> {
  return G.bandCaretTitles(doc).filter((t) => !G.mirrorsSource(t.title));
}

interface Tally {
  typed: number;
  failed: number;
  apart: number;
  unplaced: number;
  byKind: Map<string, [number, number]>;
}

const tally = (): Tally => ({ typed: 0, failed: 0, apart: 0, unplaced: 0, byKind: new Map() });

function count(into: Tally, t: Typed, failed: boolean): void {
  into.typed++;
  if (failed) into.failed++;
  const k = into.byKind.get(t.kind) ?? [0, 0];
  k[0]++;
  if (failed) k[1]++;
  into.byKind.set(t.kind, k);
}

const show = (t: Tally) => `${t.typed} typed, ${t.failed} without their line${t.failed > 0 ? ` (${[...t.byKind].filter(([, [, f]]) => f > 0).map(([k, [n, f]]) => `${k} ${f}/${n}`).join(', ')})` : ''}${t.apart > 0 ? `, ${t.apart} in a title printed in other words` : ''}${t.unplaced > 0 ? `, ${t.unplaced} in a block with no caret place` : ''}`;

async function checkBook(path: string): Promise<boolean> {
  const opts = new Options(locale ? { locale } : {});
  const reporter = new Reporter('quiet', true);
  const { book } = await openBook({ command: 'check', inputs: [path], opts, reporter });
  // The maths, music and citation engines the text needs, as a build loads them.
  await prepareEngines(book.chapters.map((c) => c.markdown), book, reporter);
  const down: 1 | -1 = book.config.layout?.writingMode === 'vertical-rl' ? -1 : 1;
  const totals = { end: tally(), middle: tally(), edge: tally() };
  let told = 0;
  for (let at = 0; at < book.chapters.length; at++) {
    if (onlyChapter !== undefined && at + 1 !== onlyChapter) continue;
    const markdown = book.chapters[at]!.markdown;
    const lines = markdown.split('\n');
    const from = lines[0] === '---' ? lines.slice(0, lines.indexOf('---', 1) + 1).join('\n').length + 1 : 0;
    const cache = E.createMeasurementCache();
    const build = (text: string) => E.buildDocument({ markdown: text, resources: book.resources, editing: true }, book.config, cache);
    const all = places(markdown, from);
    const plain = build(markdown);
    const apart = otherWords(plain);
    for (const where of ['end', 'middle', 'edge'] as const) {
      const wanted = all.filter((t) => t.where === where);
      const shown = wanted.filter((t) => !apart.some((r) => r.start <= t.at && t.at <= r.end));
      totals[where].apart += wanted.length - shown.length;
      const asked = shown.filter((t) => !unplaced(plain, t));
      totals[where].unplaced += shown.length - asked.length;
      const groups = alone ? asked.map((t) => [t]) : asked.length > 0 ? [asked] : [];
      for (const group of groups) {
        const w = written(markdown, group);
        const doc = build(w.markdown);
        for (const t of w.typed) {
          const f = fault(doc, t, down);
          count(totals[where], t, f !== undefined);
          if (f && (list || told < 12)) {
            told++;
            process.stderr.write(`${book.name}, chapter ${at + 1}, ${t.kind} (${where}): ${f}: …${JSON.stringify(w.markdown.slice(Math.max(0, t.at - 40), t.at))}|${JSON.stringify(w.markdown.slice(t.at, t.at + t.text.length + 20))}…\n`);
          }
        }
      }
    }
  }
  process.stdout.write(`${book.name}${locale ? ` (${locale})` : ''}: a break at the end of a block: ${show(totals.end)}; in the middle: ${show(totals.middle)}; at a pair's side edges: ${show(totals.edge)}\n`);
  return totals.end.failed + totals.middle.failed + totals.edge.failed > 0;
}

let failed = false;
for (const path of books) if (await checkBook(path)) failed = true;
process.exit(failed ? 1 : 0);
