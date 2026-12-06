// The check of a layout that starts from the layout before (#1639), on
// whole books: every chapter is laid out with tapes
// (`BuildDocumentOptions.tapes`), then a letter is added to a paragraph
// near its start, its middle and its end, and after each the chapter is
// laid out twice: with the tapes, where each pass starts from the last
// checkpoint before the edit, and without them. The two documents must be
// equal, object for object (pages, blocks, warnings). Every other round
// runs under a guard that freezes the pages taken after the edit, so that
// a step which would set one of them a second time throws.
//
//   bun scripts/check-edits.ts [--rounds N] [--editing] [--chapter N] [--rows] [--verify] [--apart] [--locale L] <book> [<book> …]
//
// With `--editing` every build is of the editing layout
// (`PostextContent.editing`, #1788) and each round also types what only it
// keeps: a space at the end of a paragraph and a second one inside it, an
// empty paragraph after a paragraph, a forced break at a paragraph's end.
// Every round also cuts a paragraph in two and joins the two again, at
// two places (#1813): the number of blocks changes, and the passes still
// start from a checkpoint before the cut. `--chapter` checks one chapter
// (1-based); `--rows` prints, for each edit, where its passes started,
// the pages they kept and took, and why a pass started from its first
// block.
//
// With `--verify` (#1824) a pass that could rejoin the pass before it goes
// on placing instead: the tape it ends with must be the one it would have
// taken there, and each page it places the page the pass before placed,
// their block numbers read as they are after the edit. That checks what
// tells one state from another, where the equality of the documents
// checks what was taken. `--apart` prints why the passes that tried to
// rejoin did not.
//
// A chapter is laid out here on its own, without what it would inherit
// from the chapters before it in its book: the check is of the layouts'
// equality, not of the book. Exits 1 when two documents differ. For each
// book it prints how the passes started (from a checkpoint, or from the
// first block and why) and, for its longest chapter, both times.

import { buildDocument, createLayoutTapes, createMeasurementCache, type VDTDocument } from 'postext';
// The worker's own pieces (#1642), not part of the package's face.
import { applyDocumentPatch, makePatch, sentWhole, textChange, type SentDocument } from '../../postext/dist/worker/docPatch.js';
import { Options } from '../src/args';
import { layOut } from '../src/layout';
import { Reporter } from '../src/log';
import { openBook } from '../src/session';

const argv = process.argv.slice(2);
let rounds = 2;
let editing = false;
let only: number | undefined;
let rows = false;
let verify = false;
let apart = false;
/** The edition of a book in several languages (its first when left out). */
let locale: string | undefined;
const books: string[] = [];
for (let i = 0; i < argv.length; i++) {
  if (argv[i] === '--rounds') rounds = Number(argv[++i]);
  else if (argv[i] === '--editing') editing = true;
  else if (argv[i] === '--chapter') only = Number(argv[++i]) - 1;
  else if (argv[i] === '--rows') rows = true;
  else if (argv[i] === '--locale') locale = argv[++i];
  else if (argv[i] === '--verify') verify = true;
  else if (argv[i] === '--apart') apart = true;
  else books.push(argv[i]!);
}

process.env.DISABLE_SYSTEM_FONTS_LOAD = '1';
await import('../src/env');

const PARAGRAPH_LINE = /^[\p{L}\p{N}«“"¿¡(]/u;

/** `markdown` with one letter added to a word of the paragraph line
 *  nearest `share` (0 to 1) of the way through its paragraph lines. */
function typed(markdown: string, share: number): string | undefined {
  const lines = markdown.split('\n');
  const body = lines[0] === '---' ? lines.indexOf('---', 1) + 1 : 0;
  const candidates = lines.map((l, i) => (i >= body && PARAGRAPH_LINE.test(l) && l.length > 40 ? i : -1)).filter((i) => i >= 0);
  if (candidates.length === 0) return undefined;
  const n = candidates[Math.min(candidates.length - 1, Math.floor(candidates.length * share))]!;
  const edited = lines[n]!.replace(/\p{L}[\p{L}\p{M}]{3,}/u, (w) => w + w[0]);
  if (edited === lines[n]) return undefined;
  lines[n] = edited;
  return lines.join('\n');
}

/** `markdown` with the first long word of the paragraph line nearest
 *  `share` taken out (a deletion: the text after it moves back). */
function deleted(markdown: string, share: number): string | undefined {
  const lines = markdown.split('\n');
  const body = lines[0] === '---' ? lines.indexOf('---', 1) + 1 : 0;
  const candidates = lines.map((l, i) => (i >= body && PARAGRAPH_LINE.test(l) && l.length > 40 ? i : -1)).filter((i) => i >= 0);
  if (candidates.length === 0) return undefined;
  const n = candidates[Math.min(candidates.length - 1, Math.floor(candidates.length * share))]!;
  const edited = lines[n]!.replace(/ \p{L}[\p{L}\p{M}]{5,}/u, '');
  if (edited === lines[n]) return undefined;
  lines[n] = edited;
  return lines.join('\n');
}

/** `markdown` with the paragraph line nearest `share` cut in two at its
 *  middle space (a paragraph more). */
function split(markdown: string, share: number): string | undefined {
  const lines = markdown.split('\n');
  const body = lines[0] === '---' ? lines.indexOf('---', 1) + 1 : 0;
  const candidates = lines.map((l, i) => (i >= body && PARAGRAPH_LINE.test(l) && l.length > 80 && (lines[i + 1] ?? '') === '' && (lines[i - 1] ?? '') === '' ? i : -1)).filter((i) => i >= 0);
  if (candidates.length === 0) return undefined;
  const n = candidates[Math.min(candidates.length - 1, Math.floor(candidates.length * share))]!;
  const line = lines[n]!;
  const cut = line.indexOf(' ', Math.floor(line.length / 2));
  if (cut < 0) return undefined;
  lines.splice(n, 1, line.slice(0, cut), '', line.slice(cut + 1));
  return lines.join('\n');
}

/** The paragraph line nearest `share` that stands between two blank
 *  lines, set by `edit` (which gets the lines and the line's index). */
function typedInto(markdown: string, share: number, edit: (lines: string[], n: number) => void): string | undefined {
  const lines = markdown.split('\n');
  const body = lines[0] === '---' ? lines.indexOf('---', 1) + 1 : 0;
  const candidates = lines.map((l, i) => (i >= body && PARAGRAPH_LINE.test(l) && l.length > 80 && !/[\s\\]$/.test(l) && (lines[i + 1] ?? '') === '' && (lines[i - 1] ?? '') === '' ? i : -1)).filter((i) => i >= 0);
  if (candidates.length === 0) return undefined;
  edit(lines, candidates[Math.min(candidates.length - 1, Math.floor(candidates.length * share))]!);
  const edited = lines.join('\n');
  return edited === markdown ? undefined : edited;
}

/** What the editing layout alone keeps, typed one after the other near
 *  `share`: a space at the end of a paragraph, a second space after one of
 *  its words, an empty paragraph after it, a forced break at its end. */
function* typedSpaces(start: string, share: number): Generator<[string, string]> {
  let markdown = start;
  const steps: [string, (lines: string[], n: number) => void][] = [
    ['space at the end', (lines, n) => { lines[n] += ' '; }],
    ['second space', (lines, n) => { lines[n] = lines[n]!.replace(/(\p{L}) (\p{L})/u, '$1  $2'); }],
    ['empty paragraph', (lines, n) => { lines.splice(n + 1, 0, '', ''); }],
    ['forced break at the end', (lines, n) => { lines[n] += '\\'; }],
  ];
  for (const [name, edit] of steps) {
    const next = typedInto(markdown, share, edit);
    if (next === undefined) continue;
    markdown = next;
    yield [`${name} at ${share}`, markdown];
  }
}

/** The edits of a round, made one after the other: a letter typed near
 *  the start, the middle and the end, then a paragraph cut in two and
 *  joined again at two places; in every other round also the last letter
 *  undone, a word deleted and a paragraph cut in two. */
function* editsOf(start: string, round: number): Generator<[string, string]> {
  let markdown = start;
  for (const share of [0.03, 0.5, 0.97]) {
    const next = typed(markdown, share);
    if (next === undefined) continue;
    const before = markdown;
    markdown = next;
    yield [`letter at ${share}`, markdown];
    if (round % 2 === 1 && share === 0.97) {
      markdown = before;
      yield [`undo at ${share}`, markdown];
    }
  }
  if (editing) {
    for (const edit of typedSpaces(markdown, round % 2 === 0 ? 0.8 : 0.3)) {
      markdown = edit[1];
      yield edit;
    }
  }
  // A paragraph cut in two and the two joined again (#1813), one place
  // after the other: the number of blocks changes, and with it the number
  // of every block after the cut.
  for (const share of round % 2 === 0 ? [0.2, 0.8] : [0.5, 0.95]) {
    const cut = split(markdown, share);
    if (cut === undefined) continue;
    const joined = markdown;
    yield [`paragraph cut at ${share}`, (markdown = cut)];
    yield [`paragraphs joined at ${share}`, (markdown = joined)];
  }
  if (round % 2 === 0) return;
  const gone = deleted(markdown, 0.5);
  if (gone !== undefined) yield ['word deleted at 0.5', (markdown = gone)];
  const cut = split(markdown, 0.6);
  if (cut !== undefined) yield ['paragraph cut at 0.6', (markdown = cut)];
}

// Each book is checked in a function of its own (#1651): under Bun 1.2,
// an arrow function made in the top-level loop of this module read some
// of the loop's bindings from the book before (its configuration, its
// layout), so a book was now and then laid out with another's settings.
async function checkBook(path: string): Promise<boolean> {
  const opts = new Options(locale ? { locale } : {});
  const reporter = new Reporter('quiet', true);
  const { book, fonts } = await openBook({ command: 'check', inputs: [path], opts, reporter });
  // One layout of the book the usual way: fonts and engines as a build has them.
  const whole = await layOut(book, opts, reporter, createMeasurementCache(), fonts);
  let longest = 0;
  whole.docs.forEach((d, i) => { if (d.pages.length > whole.docs[longest]!.pages.length) longest = i; });

  let edits = 0;
  let differing = 0;
  let fromCheckpoint = 0;
  let passes = 0;
  let placedAgain = 0;
  let patched = 0;
  let pagesSent = 0;
  let pagesKeptByTapes = 0;
  let sendMs = 0;
  let pagesKept = 0;
  let pagesTaken = 0;
  let rejoined = 0;
  let pagesSeen = 0;
  const builtAgain = new Map<string, number>();
  const reasons = new Map<string, number>();
  const apartWhy = new Map<string, number>();
  const verifying = { failures: [] as string[], verified: 0 };
  let timing = '';
  for (let at = 0; at < book.chapters.length; at++) {
    if (only !== undefined && at !== only) continue;
    const cache = createMeasurementCache();
    const tapes = createLayoutTapes();
    let markdown = book.chapters[at]!.markdown;
    // The build without tapes also places every pass of its search, where
    // a build takes the layout of an earlier pass placed with the same band
    // caps (#1813), and measures every block at every pass, where a build
    // takes the measures an earlier pass kept (#1824): the two documents
    // are compared on those too.
    const flags = globalThis as { __postextPlaceEveryPass?: boolean; __postextNoKeptMeasures?: boolean };
    const build = (withTapes: boolean) => {
      flags.__postextPlaceEveryPass = !withTapes;
      flags.__postextNoKeptMeasures = !withTapes;
      (globalThis as { __postextVerifyRejoin?: typeof verifying }).__postextVerifyRejoin = verify && withTapes ? verifying : undefined;
      try {
        return buildDocument({ markdown, resources: book.resources, ...(editing ? { editing: true } : {}) }, book.config, cache, withTapes ? { tapes } : undefined);
      } finally {
        flags.__postextPlaceEveryPass = false;
        flags.__postextNoKeptMeasures = false;
      }
    };
    // What the layout worker and its client do with each document built
    // with tapes (#1642): the worker sends it as it differs from the one
    // before, the client puts it together from the one it holds.
    let seq = 1;
    const opened = build(true);
    let sent: SentDocument = sentWhole(opened, seq);
    let held: VDTDocument = structuredClone(opened);
    let tapedMs = 0;
    let plainMs = 0;
    for (let round = 0; round < rounds; round++) {
      // Every other round under the guard: the pages taken after the edit
      // are frozen, so a step that would set one again throws (and the
      // build is done again, counted below) where it would go unseen.
      (globalThis as { __postextGuardTaken?: boolean }).__postextGuardTaken = round % 2 === 1;
      for (const [share, next] of editsOf(markdown, round)) {
        const before = markdown;
        markdown = next;
        edits++;
        let t0 = performance.now();
        const taped = build(true);
        tapedMs += performance.now() - t0;
        const stats = tapes.stats;
        t0 = performance.now();
        const plain = build(false);
        plainMs += performance.now() - t0;
        passes += stats.passes;
        placedAgain += stats.placedAgain;
        pagesKept += stats.pagesKept.reduce((a, b) => a + (b ?? 0), 0);
        pagesTaken += stats.pagesTaken.reduce((a, b) => a + (b ?? 0), 0);
        rejoined += stats.rejoinedAt.filter((b) => b !== undefined).length;
        pagesSeen += stats.passes * taped.pages.length;
        if (stats.builtAgain) builtAgain.set(stats.builtAgainAt ?? '?', (builtAgain.get(stats.builtAgainAt ?? '?') ?? 0) + 1);
        stats.apartAt.forEach((why, i) => {
          if (why === undefined || stats.rejoinedAt[i] !== undefined) return;
          const kind = `${/cut|joined/.test(share) ? 'a block more or fewer' : 'as many blocks'}: ${why.replace(/^block \d+: /, '').replace(/\d+/g, 'N')}`;
          apartWhy.set(kind, (apartWhy.get(kind) ?? 0) + 1);
        });
        if (verifying.failures.length > 0) {
          for (const failure of verifying.failures.splice(0)) {
            differing++;
            if (differing <= 6) process.stderr.write(`${book.name}, chapter ${at + 1}, edit at ${share}: ${failure}\n`);
          }
        }
        stats.startedAt.forEach((b, i) => {
          if (b > 0) fromCheckpoint++;
          else reasons.set(stats.reasons[i] || 'the checkpoint is at the first block', (reasons.get(stats.reasons[i] || 'the checkpoint is at the first block') ?? 0) + 1);
        });
        // As the worker sends it: the pages the tapes kept are named, and
        // so are those placed again that hold what the page before held.
        const keptByTapes = taped.pages.filter((page) => sent.pages.includes(page)).length;
        t0 = performance.now();
        const patch = structuredClone(makePatch(taped, sent, false, () => textChange(before, markdown)));
        sendMs += performance.now() - t0;
        sent = { seq: ++seq, pages: [...taped.pages], blocks: [...taped.blocks] };
        held = applyDocumentPatch(patch, held);
        pagesSent += patch.pages.filter((p) => typeof p !== 'number').length;
        pagesKeptByTapes += keptByTapes;
        // A block of the list is the block its page holds, on the client too.
        const inPages = new Set<object>(held.pages.flatMap((page) => [...page.columns.flatMap((column) => column.blocks), ...(page.floats ?? [])]));
        const onPages = new Set<object>(taped.pages.flatMap((page) => [...page.columns.flatMap((column) => column.blocks), ...(page.floats ?? [])]));
        const apartAt = taped.blocks.findIndex((block, i) => onPages.has(block) && !inPages.has(held.blocks[i]!));
        if (apartAt >= 0 || JSON.stringify(held) !== JSON.stringify(taped)) {
          patched++;
          if (apartAt >= 0 && patched <= 2) process.stderr.write(`${book.name}, chapter ${at + 1}, edit at ${share}: block ${apartAt} of the list put together is not the block of its page\n`);
          else if (patched <= 2) {
            const a = JSON.stringify(held);
            const b = JSON.stringify(taped);
            let i = 0;
            while (i < a.length && a[i] === b[i]) i++;
            process.stderr.write(`${book.name}, chapter ${at + 1}, edit at ${share}: the document put together differs from the one built\n  together: …${a.slice(Math.max(0, i - 160), i + 120)}…\n  built:    …${b.slice(Math.max(0, i - 160), i + 120)}…\n`);
          }
        }
        if (rows) process.stderr.write(`  ${share}: started ${stats.startedAt.join(',')} kept ${stats.pagesKept.join(',')} taken ${stats.pagesTaken.join(',')} rejoined ${stats.rejoinedAt.join(',')}${stats.placedAgain ? `, ${stats.placedAgain} placed again` : ''}${stats.builtAgain ? ', the build done again' : ''} | ${stats.reasons.join(' | ')}\n`);
        if (JSON.stringify(taped) !== JSON.stringify(plain)) {
          differing++;
          if (differing <= 3) {
            const a = JSON.stringify(taped);
            const b = JSON.stringify(plain);
            let i = 0;
            while (i < a.length && a[i] === b[i]) i++;
            process.stderr.write(`${book.name}, chapter ${at + 1}, edit at ${share}: the documents differ\n  tapes: …${a.slice(Math.max(0, i - 160), i + 120)}…\n  plain: …${b.slice(Math.max(0, i - 160), i + 120)}…\n`);
          }
        }
      }
    }
    if (at === longest && plainMs > 0) timing = `; longest chapter (${whole.docs[at]!.pages.length} pp), ${rounds * 3}+ edits: ${Math.round(tapedMs)} ms with tapes, ${Math.round(plainMs)} ms without`;
  }
  const why = [...reasons].sort((a, b) => b[1] - a[1]).map(([r, n]) => `${n} ${r}`).join('; ');
  process.stdout.write(`${book.name}: ${edits} edits, ${differing} differing; ${fromCheckpoint} of ${passes} passes from a checkpoint, ${placedAgain} placed again${why ? ` (from the first block: ${why})` : ''}; ${rejoined} rejoined the pass before; ${patched} put together from pieces differing, ${pagesSent} pages sent of ${edits === 0 ? 0 : Math.round(pagesSeen / Math.max(1, passes) * edits)} (${pagesKeptByTapes} kept by the tapes, the others named by what they hold; told apart and copied in ${Math.round(sendMs)} ms); of ${pagesSeen} pages, ${pagesKept} kept before the edit and ${pagesTaken} taken after it${timing}\n`);
  for (const [at, n] of [...builtAgain].sort((a, b) => b[1] - a[1])) process.stdout.write(`  ${n} builds done again: ${at}\n`);
  if (verify) process.stdout.write(`  ${verifying.verified} passes that could rejoin went on to their end and were compared\n`);
  if (apart) for (const [why, n] of [...apartWhy].sort((a, b) => b[1] - a[1])) process.stdout.write(`  ${n} passes apart, ${why}\n`);
  return differing > 0 || patched > 0;
}

let failed = false;
for (const path of books) if (await checkBook(path)) failed = true;
process.exit(failed ? 1 : 0);
