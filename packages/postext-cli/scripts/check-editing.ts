// The checks of the editing layout (`PostextContent.editing`, #1788) on
// whole books.
//
//   bun scripts/check-editing.ts [--carets] [--spaces] [--opening] [--places] [--hash] <book> [<book> …]
//
// Every chapter is laid out on its own, as `check-edits.ts` does.
//
// 1. A text that keeps nothing is laid out as without the option. Each
//    chapter is first cleaned of what the option keeps (the spaces a
//    block opens with, spaces in a row, spaces at a line's end, blank
//    lines in a row, the blank lines that open or end it), then laid out
//    with the option and without it: the two documents must be equal,
//    object for object, but for the flag the one says it was on with
//    (`VDTDocument.editing`).
// 2. `--carets`: in the chapter as written, laid out with the option,
//    every offset of the body answers `caretRect`, and the carets of
//    offsets in order never go back on a line (by more than a thousandth
//    of a pixel). Blocks that hold text set right to left are left out
//    of the second count (in a line of two directions the order of the
//    offsets is not the order on the sheet, and the letters of a joining
//    script change width with their neighbours); the unit tests of the
//    engine cover a right-to-left paragraph. Two more counts, on the
//    lines themselves (#1806):
//    - every letter and digit a line prints is the one the Markdown holds
//      at the place the line gives it (`plainStart` and the block's
//      `sourceMap`, walked segment by segment as the caret walks them). A
//      line whose range is not its own fails here: the caret would stand
//      beside one character for another's offset. Text the layout wrote
//      (a contents row, an index entry, a citation's label, a printed
//      address) maps to one place of the source and is left out.
//    - a click on a caret gives the caret back: `caretAt` at the middle
//      of `caretRect(offset)` answers an offset whose caret is that one.
//      A caret no click answers is counted apart and fails nothing: it
//      stands outside its block's box, after punctuation that hangs past
//      the line's end. Right-to-left text is left out of this count too.
// 3. `--spaces`: a space typed at the end of a paragraph moves nothing.
//    The cleaned chapter is laid out with the option once more, with a
//    space after every paragraph of running text: the blocks and lines
//    are the same, in the same places.
// 4. `--opening` (#1805): a space typed where a paragraph begins has its
//    place. The cleaned chapter is laid out with the option once more,
//    with a space before every paragraph of running text: the blocks are
//    the same, each of those paragraphs reads as before with the space
//    in front, every offset answers `caretRect`, none goes back on its
//    line, every letter is the source's at its place, and the caret
//    after each typed space stands on the line of the caret before it,
//    further along. So does a space typed where the line after every
//    forced break of a text block begins (#1809, `typedSpaces.ts`).
// 5. `--places` (#1810): every character a person writes has a place of
//    its own. For each character of the blocks the Markdown reads as text,
//    where the block prints the character the source holds there, the
//    caret before it and the caret after it stand at two places, with the
//    option and without it. The two are asked as they come, with the side
//    of the character after, and each with the character's own side: a
//    space a line's wrap took, and a run set against the direction of its
//    line, have one place on one side and two on another. A formula's TeX,
//    a score's source and what a directive draws are no text of a block.
//    A heading whose design prints other words in its place (the value of
//    an attribute) has one place for its line, and is counted apart, as
//    is what an exercise draws or keeps for its answers (#1812). The
//    letters of the chips the pages print are asked too (#1811).
// 6. `--hash`: prints the layout hash (`vdtHash.ts`) of each book laid out
//    without the option, to compare with another build of the engine.
//
// Exits 1 when a check fails.

import { buildDocument, caretAt, caretRect, createMeasurementCache, parseMarkdown, segmentPlainLength, type VDTDocument } from 'postext';
import { bandCaretTitles, bandTitleBlocks, bandTitleOwner, caretSpot, mirrorsSource } from 'postext/geometry';
import { Options } from '../src/args';
import { Reporter } from '../src/log';
import { openBook } from '../src/session';
import { vdtHash } from './vdtHash';
import { untyped, withBreakSpaces } from './typedSpaces';

const argv = process.argv.slice(2);
const carets = argv.includes('--carets');
const hash = argv.includes('--hash');
const spaces = argv.includes('--spaces');
const opening = argv.includes('--opening');
const placesAsked = argv.includes('--places');
const books = argv.filter((a) => !a.startsWith('--'));

process.env.DISABLE_SYSTEM_FONTS_LOAD = '1';
await import('../src/env');

/** Where the body of `markdown` begins: after its front matter. */
function bodyStart(markdown: string): number {
  const lines = markdown.split('\n');
  return lines[0] === '---' ? lines.slice(0, lines.indexOf('---', 1) + 1).join('\n').length + 1 : 0;
}

/** `markdown` without the spaces its blocks open with, as the editing
 *  layout reads them (#1805): the ones a paragraph begins with, the ones
 *  after a marker's own, and an ideographic space in either place. */
function unopened(markdown: string): string {
  const from = bodyStart(markdown);
  const drop: number[] = [];
  for (const block of parseMarkdown(markdown, { editing: true })) {
    const map = block.sourceMap;
    if (!map) continue;
    for (let i = 0; i < block.text.length && (block.text[i] === ' ' || block.text[i] === '\u3000'); i++) {
      if (map[i]! >= from && markdown[map[i]!] === block.text[i]) drop.push(map[i]!);
    }
  }
  if (drop.length === 0) return markdown;
  const gone = new Set(drop);
  let out = '';
  for (let i = 0; i < markdown.length; i++) if (!gone.has(i)) out += markdown[i];
  return out;
}

/** `markdown` without what the editing layout keeps. */
function cleaned(written: string): string {
  const markdown = unopened(written);
  const lines = markdown.split('\n');
  const body = lines[0] === '---' ? lines.indexOf('---', 1) + 1 : 0;
  const out = lines.slice(0, body);
  let blank = true;
  const rest = lines.slice(body);
  for (let i = 0; i < rest.length; i++) {
    // What opens a line after that is indentation: it stays. A forced
    // break keeps the spaces before it, and leaves an empty line where
    // nothing follows it in its paragraph.
    let line = rest[i]!.replace(/[ \t\u3000]+$/, '').replace(/(\S) {2,}/g, '$1 ').replace(/ +\\$/, '\\');
    if (line.endsWith('\\') && ((rest[i + 1] ?? '').trim() === '' || /^\s*\\$/.test(rest[i + 1]!) || /^\s*\\$/.test(line))) line = line.slice(0, -1).trimEnd();
    if (line === '') {
      if (!blank) out.push('');
      blank = true;
    } else {
      out.push(line);
      blank = false;
    }
  }
  while (out.length > body && out[out.length - 1] === '') out.pop();
  return out.join('\n');
}

/** `markdown` with a space typed where every paragraph of running text
 *  begins (a line that opens with a letter, after a blank line and
 *  outside a fence), and the offset of each of those spaces. */
function opened(markdown: string): { markdown: string; typed: number[] } {
  const lines = markdown.split('\n');
  const body = lines[0] === '---' ? lines.indexOf('---', 1) + 1 : 0;
  const typed: number[] = [];
  let fence: string | undefined;
  let at = lines.slice(0, body).reduce((n, line) => n + line.length + 1, 0);
  for (let i = body; i < lines.length; i++) {
    const line = lines[i]!;
    const mark = /^\s*(`{3,}|~{3,}|\$\$)/.exec(line)?.[1];
    if (mark && fence === undefined) fence = mark[0] === '$' ? (line.trim().length > 2 && line.trim().endsWith('$$') ? undefined : '$$') : mark;
    else if (mark && fence !== undefined && mark.startsWith(fence)) fence = undefined;
    else if (fence === undefined && /^\p{L}/u.test(line) && (i === body || lines[i - 1] === '')) {
      lines[i] = ` ${line}`;
      typed.push(at);
    }
    at += lines[i]!.length + 1;
  }
  return { markdown: lines.join('\n'), typed };
}

/** `markdown` with a space typed at the end of every paragraph of running
 *  text: a line that opens with a letter and stands before a blank line. */
function spaced(markdown: string): string {
  const lines = markdown.split('\n');
  const body = lines[0] === '---' ? lines.indexOf('---', 1) + 1 : 0;
  for (let i = body; i < lines.length; i++) {
    if (/^\p{L}/u.test(lines[i]!) && !/[\\|]$/.test(lines[i]!) && (lines[i + 1] ?? '') === '') lines[i] += ' ';
  }
  return lines.join('\n');
}

const r2 = (n: number) => Math.round(n * 100) / 100;

/** What a reader sees of `doc`: every block's place, every line's text
 *  (but for the spaces after it) and place. */
function seen(doc: VDTDocument): string[] {
  const out: string[] = [];
  for (const b of doc.blocks) {
    out.push(`${b.id} ${b.type} ${b.pageIndex}/${b.columnIndex} ${r2(b.bbox.x)},${r2(b.bbox.y)},${r2(b.bbox.width)},${r2(b.bbox.height)}`);
    for (const l of b.lines) out.push(` ${l.text.trimEnd()}|${r2(l.bbox.x)},${r2(l.bbox.y)},${r2(l.bbox.width)}|${r2(l.baseline)}|${l.hyphenated ? 1 : 0}`);
  }
  return out;
}

/** How far back a caret may stand from the one before it on its line and
 *  still count as in place: a thousandth of a pixel (the two are sums of
 *  the same widths taken in another order). */
const BACK = 1e-3;

const RTL = /[֐-ࣿיִ-﷿ﹰ-ﻼ]/;

/** The ids the carets of right-to-left text answer under. */
function rightToLeftBlocks(doc: VDTDocument): Set<string> {
  const rtlBlocks = new Set(doc.blocks.filter((b) => b.lines.some((l) => RTL.test(l.text))).map((b) => b.id));
  // A title printed in a band answers under its heading's id, or its
  // page's band.
  doc.pages.forEach((_, pageIndex) => {
    for (const title of bandTitleBlocks(doc, pageIndex)) {
      if (title.lines.some((l) => RTL.test(l.text))) rtlBlocks.add(bandTitleOwner(title) ?? `band${pageIndex}`);
    }
  });
  return rtlBlocks;
}

/** Every offset of `markdown`'s body against `doc`: how many have no
 *  caret, and how many go back on their line. */
function caretFaults(doc: VDTDocument, markdown: string): { offsets: number; none: number; back: number; first?: string } {
  const lines = markdown.split('\n');
  const from = lines[0] === '---' ? lines.slice(0, lines.indexOf('---', 1) + 1).join('\n').length + 1 : 0;
  const rtlBlocks = rightToLeftBlocks(doc);
  // A paragraph an exercise composed prints its words in its own order.
  for (const b of doc.blocks) if (b.sourceStart === b.sourceEnd && b.sourceMap?.some((o) => o !== b.sourceStart)) rtlBlocks.add(b.id);
  let [none, back] = [0, 0];
  let first: string | undefined;
  let before: { key: string; at: number } | undefined;
  for (let offset = from; offset <= markdown.length; offset++) {
    const c = caretRect(doc, offset);
    if (!c) {
      none++;
      first ??= `no caret at ${offset}: …${JSON.stringify(markdown.slice(Math.max(0, offset - 30), offset + 30))}…`;
      before = undefined;
      continue;
    }
    const upright = Math.abs(c.to.y - c.from.y) >= Math.abs(c.to.x - c.from.x);
    const key = `${c.pageIndex}:${c.blockId}:${Math.round((upright ? c.from.y : c.from.x) * 10)}`;
    const at = upright ? c.from.x : c.from.y;
    if (before && before.key === key && !rtlBlocks.has(c.blockId) && at - before.at < -BACK) {
      back++;
      first ??= `back at ${offset} (${before.at.toFixed(1)} → ${at.toFixed(1)}): …${JSON.stringify(markdown.slice(Math.max(0, offset - 30), offset + 30))}…`;
    }
    before = { key, at };
  }
  return { offsets: markdown.length - from + 1, none, back, ...(first ? { first } : {}) };
}

type Segment = NonNullable<VDTDocument['blocks'][number]['lines'][number]['segments']>[number];

/** A segment that stands for a construct of the source, or that the layout
 *  added: no character of it is compared with the source's. */
function isAtom(seg: Segment): boolean {
  return seg.kind !== 'text' || seg.inserted === true || seg.leader !== undefined || seg.refContinues === true || seg.refResourceId !== undefined
    || seg.footnoteId !== undefined || seg.chip !== undefined || seg.mathRender !== undefined || seg.swatch !== undefined || seg.tab !== undefined || seg.labelTab === true || seg.captionLabel === true;
}

/** A soft hyphen or a zero-width space: text a line may leave unprinted. */
function unprinted(c: string | undefined): boolean {
  return c === '­' || c === '​';
}

/** Whether a printed character is the source's: the same letter, in
 *  another case (a heading in capitals, small capitals), without its
 *  accent (Greek capitals) or in another form of the same character. */
function sameLetter(printed: string, source: string | undefined): boolean {
  if (source === undefined) return false;
  if (printed === source) return true;
  const bare = (c: string) => c.normalize('NFKD').replace(/\p{M}/gu, '').toLowerCase();
  return bare(printed) === bare(source) || printed.toLowerCase() === source.toLowerCase() || printed.toUpperCase() === source.toUpperCase();
}

/** The lines of `doc` against `markdown`: how many letters and digits
 *  were compared, and how many are not the source's. */
function letterFaults(doc: VDTDocument, markdown: string): { letters: number; wrong: number; first?: string } {
  let letters = 0;
  let wrong = 0;
  let first: string | undefined;
  for (const block of doc.blocks) {
    const map = block.sourceMap;
    if (!map || block.sourceChapter !== undefined) continue;
    const prefix = block.plainPrefixLen ?? 0;
    for (const line of block.lines) {
      const segs = line.segments;
      if (!segs || line.plainStart === undefined) continue;
      const added = line.hyphenated === true && line.hardHyphen !== true;
      let p = line.plainStart - prefix;
      segs.forEach((seg, i) => {
        const len = segmentPlainLength(seg, i === segs.length - 1 && added, i === 0 && line.repeatedHyphen === true);
        if (isAtom(seg)) {
          p += len;
          return;
        }
        const skip = new Set<number>(seg.kashida ?? []);
        if (i === 0 && line.repeatedHyphen && seg.text.startsWith('-')) skip.add(0);
        let q = p;
        let end = p + len;
        for (let k = 0; k < seg.text.length && q < end; k++) {
          if (skip.has(k)) continue;
          // An author's soft hyphen or zero-width space the line does not
          // print is a character of the text between two of the line's.
          while (unprinted(markdown[map[q]!]) && seg.text[k] !== markdown[map[q]!]) { q++; p++; end++; }
          const at = map[q];
          const generated = q < 0 || at === undefined || at === map[q - 1] || at === map[q + 1];
          q++;
          const c = seg.text[k]!;
          if (generated || !/[\p{L}\p{N}]/u.test(c)) continue;
          const source = markdown[at!];
          // A character reference (`&eacute;`) and a typed replacement
          // (`--`, `...`, a straight quote) print another character.
          if (source === '&' || (source !== undefined && !/[\p{L}\p{N}]/u.test(source))) continue;
          letters++;
          if (sameLetter(c, source)) continue;
          wrong++;
          first ??= `${block.id}: the line ${JSON.stringify(line.text.slice(0, 24))} prints ${JSON.stringify(c)} for offset ${at}, where the Markdown holds ${JSON.stringify(markdown.slice(at!, at! + 12))}`;
        }
        p += len;
      });
    }
  }
  return { letters, wrong, ...(first ? { first } : {}) };
}

/** Every offset of the body a block of text holds: how many clicks on
 *  its caret answer another one, and how many answer nothing. */
function clickFaults(doc: VDTDocument, markdown: string): { clicks: number; astray: number; unanswered: number; first?: string } {
  const lines = markdown.split('\n');
  const from = lines[0] === '---' ? lines.slice(0, lines.indexOf('---', 1) + 1).join('\n').length + 1 : 0;
  const near = (a: { x: number; y: number }, b: { x: number; y: number }) => Math.abs(a.x - b.x) < 0.01 && Math.abs(a.y - b.y) < 0.01;
  let clicks = 0;
  let astray = 0;
  let unanswered = 0;
  let first: string | undefined;
  // Right-to-left text is left out, as it is of the carets' order: the
  // letters of a joining script change width with their neighbours, and
  // a caret inside a word is not where a click between two letters falls.
  const rtlBlocks = rightToLeftBlocks(doc);
  for (let offset = from; offset <= markdown.length; offset++) {
    // Only the offsets a block of text holds: one in the syntax between
    // two blocks, or in the front matter, is answered by the nearest text,
    // whose own offset a click there gives.
    if (!caretSpot(doc, offset)) continue;
    const c = caretRect(doc, offset);
    if (!c || rtlBlocks.has(c.blockId)) continue;
    clicks++;
    // The click is on the caret's middle, then a quarter of a pixel to
    // either side of it along the line: a caret at a line's end stands on
    // the edge of its block, where a point is neither in nor out.
    const length = Math.hypot(c.to.x - c.from.x, c.to.y - c.from.y) || 1;
    const along = { x: -(c.to.y - c.from.y) / length, y: (c.to.x - c.from.x) / length };
    let hit: ReturnType<typeof caretAt> = null;
    let found = false;
    for (const step of [0, 0.25, -0.25]) {
      const at = caretAt(doc, c.pageIndex, (c.from.x + c.to.x) / 2 + along.x * step, (c.from.y + c.to.y) / 2 + along.y * step);
      if (!at) continue;
      hit ??= at;
      const back = at.offset === offset ? c : caretRect(doc, at.offset, at.affinity ? { affinity: at.affinity } : undefined);
      if (back && back.pageIndex === c.pageIndex && near(back.from, c.from) && near(back.to, c.to)) {
        found = true;
        break;
      }
    }
    if (found) continue;
    if (!hit) {
      unanswered++;
      continue;
    }
    astray++;
    first ??= `a click on the caret of ${offset} answers ${hit.offset}: …${JSON.stringify(markdown.slice(Math.max(0, offset - 20), offset + 20))}…`;
  }
  return { clicks, astray, unanswered, ...(first ? { first } : {}) };
}

const clusters = new Intl.Segmenter(undefined, { granularity: 'grapheme' });

/** A character the page gives no room to: a caret before it and one after
 *  it may be the same. */
function roomless(c: string): boolean {
  return /^[\u00ad\u200b-\u200f\u2028-\u202e\u2060-\u2064\ufe00-\ufe0f\ufeff]$/.test(c) || /^\p{M}$/u.test(c);
}

/** The offsets of the source `doc` prints (in its lines and in the texts
 *  its designs draw from the document), and those of its chips' letters. */
function printedOffsets(doc: VDTDocument): { printed: Set<number>; chips: number[] } {
  const [printed, chips] = [new Set<number>(), [] as number[]];
  for (const block of doc.blocks) {
    const map = block.sourceMap;
    if (!map || block.sourceChapter !== undefined) continue;
    for (const line of block.lines) {
      if (line.plainStart === undefined || line.plainEnd === undefined) continue;
      let p = line.plainStart - (block.plainPrefixLen ?? 0);
      for (let q = p; q < p + line.plainEnd - line.plainStart; q++) if (map[q] !== undefined) printed.add(map[q]!);
      (line.segments ?? []).forEach((seg, i, segs) => {
        const at = map[p];
        if (seg.chip?.sourceOffsets && !seg.chip.blank && at !== undefined) for (const rel of seg.chip.sourceOffsets) chips.push(at + rel);
        p += segmentPlainLength(seg, i === segs.length - 1 && line.hyphenated === true && line.hardHyphen !== true, i === 0 && line.repeatedHyphen === true);
      });
    }
  }
  for (let i = 0; i < doc.pages.length; i++) for (const t of bandTitleBlocks(doc, i)) for (const at of t.sourceMap ?? []) printed.add(at);
  return { printed, chips };
}

/** The text a person writes, character by character, against `doc`: how
 *  many characters were asked, and how many have the caret before them and
 *  the caret after them at one place. The characters are those of the
 *  blocks the Markdown reads as text (`sourceMap`), where the block prints
 *  the character the source holds there: a formula's TeX, a score's
 *  source and what a directive draws are no text of a block. */
function placeFaults(doc: VDTDocument, markdown: string): { asked: number; apart: number; shared: number; kinds: Map<string, number>; firsts: Map<string, string> } {
  const from = bodyStart(markdown);
  const kinds = new Map<string, number>();
  const firsts = new Map<string, string>();
  let [asked, apart, shared] = [0, 0, 0];
  // The place of an offset as it is asked, or with a side. A space a
  // line's wrap took has the end of its line on one side and the start of
  // the next on the other; a run set against its line's direction has its
  // two ends at one place on either side, and two with each end's own.
  const place = (offset: number, affinity?: 'upstream' | 'downstream'): string | undefined => {
    const c = caretRect(doc, offset, affinity ? { affinity } : undefined);
    return c ? `${c.pageIndex}:${c.from.x.toFixed(2)},${c.from.y.toFixed(2)},${c.to.x.toFixed(2)},${c.to.y.toFixed(2)}` : undefined;
  };
  // Headings a design prints in other words: no text of the band or of
  // the heading's own design mirrors their line.
  const unprinted: Array<{ start: number; end: number }> = bandCaretTitles(doc).filter((t) => !mirrorsSource(t.title));
  for (const b of doc.blocks) {
    if (b.type !== 'heading' || !b.designOverlay || b.sourceStart === undefined || b.sourceEnd === undefined) continue;
    const { sourceStart: start, sourceEnd: end } = b;
    if (!b.designOverlay.blocks.some((t) => t.kind === 'text' && mirrorsSource(t) && t.sourceStart! >= start && t.sourceEnd! <= end)) unprinted.push({ start, end });
  }
  const ask = (offset: number, next: number, kind: string): void => {
    const a = place(offset);
    asked++;
    if (a === undefined || a !== place(next) || place(offset, 'downstream') !== place(next, 'downstream') || place(offset, 'downstream') !== place(next, 'upstream')) return;
    shared++;
    kinds.set(kind, (kinds.get(kind) ?? 0) + 1);
    if (!firsts.has(kind)) firsts.set(kind, `the carets of ${offset} and ${next} share a place (${kind}): …${JSON.stringify(markdown.slice(Math.max(0, offset - 30), offset))}|${JSON.stringify(markdown.slice(offset, offset + 30))}…`);
  };
  const { printed, chips } = printedOffsets(doc);
  let exercise = 0;
  for (const block of parseMarkdown(markdown, { editing: true })) {
    if (block.containerName === 'exercise') exercise += block.type === 'containerStart' ? 1 : -1;
    const map = block.sourceMap;
    const text = block.text;
    if (!map || map.length === 0 || map.length !== text.length || map[0]! < from) continue;
    for (const { segment, index } of clusters.segment(text)) {
      const offset = map[index]!;
      // The character as the source writes it, alone at its place.
      if (segment !== markdown.slice(offset, offset + segment.length) || segment === '\n' || [...segment].every(roomless)) continue;
      const end = index + segment.length;
      if ((block.type === 'heading' && unprinted.some((t) => t.start <= offset && offset < t.end)) || (exercise > 0 && !printed.has(offset))) apart++;
      else ask(offset, end < map.length ? map[end]! : offset + segment.length, block.type);
    }
  }
  for (const offset of chips) if (/[\p{L}\p{N}]/u.test(markdown[offset] ?? '') && !/\p{M}/u.test(markdown[offset + 1] ?? '')) ask(offset, offset + 1, 'chip');
  return { asked, apart, shared, kinds, firsts };
}

/** How far a caret must stand from the one before a typed space to count
 *  as moved by it, in pixels. */
const ADVANCE = 0.01;

/** The spaces typed at `typed` in `markdown` (`opened`) against the
 *  reading of the text without them and the layout `doc` of the text with
 *  them: whether the blocks are the same but for those spaces, and how
 *  many of them have no place of their own on the page. */
function openingFaults(doc: VDTDocument, before: string, markdown: string, typed: number[]): { read: boolean; unplaced: number; first?: string } {
  const was = parseMarkdown(before, { editing: true });
  const now = parseMarkdown(markdown, { editing: true });
  let first: string | undefined;
  let changed = 0;
  let read = was.length === now.length;
  if (!read) first = `${was.length} blocks become ${now.length}`;
  for (let i = 0; read && i < was.length; i++) {
    if (was[i]!.type === now[i]!.type && was[i]!.text === now[i]!.text) continue;
    if (was[i]!.type === now[i]!.type && untyped(now[i]!.text) === untyped(was[i]!.text) && now[i]!.text.length > was[i]!.text.length) changed += now[i]!.text.length - was[i]!.text.length;
    else {
      read = false;
      first = `block ${i}, ${was[i]!.type} ${JSON.stringify(was[i]!.text.slice(0, 40))}, reads ${now[i]!.type} ${JSON.stringify(now[i]!.text.slice(0, 40))}`;
    }
  }
  if (read && changed !== typed.length) {
    read = false;
    first = `${typed.length} spaces typed, ${changed} read`;
  }
  let unplaced = 0;
  for (const at of typed) {
    const a = caretRect(doc, at);
    const b = caretRect(doc, at + 1);
    const place = (c: NonNullable<typeof a>) => {
      const upright = Math.abs(c.to.y - c.from.y) >= Math.abs(c.to.x - c.from.x);
      return { line: `${c.pageIndex}:${c.blockId}:${Math.round((upright ? c.from.y : c.from.x) * 10)}`, at: upright ? c.from.x : c.from.y };
    };
    if (a && b && place(a).line === place(b).line && Math.abs(place(b).at - place(a).at) > ADVANCE) continue;
    unplaced++;
    first ??= `the space typed at ${at} has no place (${a ? place(a).at.toFixed(2) : 'no caret'} → ${b ? place(b).at.toFixed(2) : 'no caret'}): …${JSON.stringify(markdown.slice(Math.max(0, at - 20), at + 40))}…`;
  }
  return { read, unplaced, ...(first ? { first } : {}) };
}

async function checkBook(path: string): Promise<boolean> {
  const opts = new Options({});
  const reporter = new Reporter('quiet', true);
  const { book } = await openBook({ command: 'check', inputs: [path], opts, reporter });
  let differing = 0;
  let keeping = 0;
  let offsets = 0;
  let none = 0;
  let back = 0;
  let letters = 0;
  let wrong = 0;
  let clicks = 0;
  let astray = 0;
  let unanswered = 0;
  let moved = 0;
  let spacedChapters = 0;
  let typedSpaces = 0;
  let [asked, apart, shared] = [0, 0, 0];
  const sharedKinds = new Map<string, number>();
  let told = 0;
  let misread = 0;
  let unplaced = 0;
  const off: VDTDocument[] = [];
  for (let at = 0; at < book.chapters.length; at++) {
    const written = book.chapters[at]!.markdown;
    const cache = createMeasurementCache();
    const build = (markdown: string, editing: boolean) => buildDocument({ markdown, resources: book.resources, ...(editing ? { editing: true } : {}) }, book.config, cache);
    const text = cleaned(written);
    const plain = build(text, false);
    const typed = build(text, true);
    if (typed.editing !== true || JSON.stringify({ ...typed, editing: undefined }) !== JSON.stringify(plain)) {
      differing++;
      if (differing <= 3) {
        const a = JSON.stringify({ ...typed, editing: undefined });
        const b = JSON.stringify(plain);
        let i = 0;
        while (i < a.length && a[i] === b[i]) i++;
        process.stderr.write(`${book.name}, chapter ${at + 1}: the editing layout of a text that keeps nothing differs\n  editing: …${a.slice(Math.max(0, i - 160), i + 120)}…\n  plain:   …${b.slice(Math.max(0, i - 160), i + 120)}…\n`);
      }
    }
    if (spaces) {
      const withSpaces = spaced(text);
      const a = seen(typed);
      const b = seen(build(withSpaces, true));
      const i = a.findIndex((line, n) => line !== b[n]);
      if (withSpaces !== text) spacedChapters++;
      if (i >= 0 || a.length !== b.length) {
        moved++;
        if (moved <= 3) process.stderr.write(`${book.name}, chapter ${at + 1}: a space typed at the end of a paragraph moves the layout\n  without: ${(a[i] ?? '(nothing)').slice(0, 200)}\n  with:    ${(b[i] ?? '(nothing)').slice(0, 200)}\n`);
      }
    }
    if (opening) {
      const withOpening = withBreakSpaces(opened(text));
      if (withOpening.typed.length > 0) {
        const doc = build(withOpening.markdown, true);
        const faults = openingFaults(doc, text, withOpening.markdown, withOpening.typed);
        const stops = caretFaults(doc, withOpening.markdown);
        const own = letterFaults(doc, withOpening.markdown);
        letters += own.letters;
        wrong += own.wrong;
        typedSpaces += withOpening.typed.length;
        if (!faults.read) misread++;
        unplaced += faults.unplaced;
        offsets += stops.offsets;
        none += stops.none;
        back += stops.back;
        const first = faults.first ?? stops.first ?? own.first;
        if (first) process.stderr.write(`${book.name}, chapter ${at + 1}, a space typed where every paragraph begins: ${first}\n`);
      }
    }
    if (placesAsked) {
      // With the option and without it: the caret is asked of both pages.
      for (const editing of [true, false]) {
        const faults = placeFaults(build(written, editing), written);
        asked += faults.asked;
        apart += faults.apart;
        shared += faults.shared;
        for (const [kind, n] of faults.kinds) sharedKinds.set(kind, (sharedKinds.get(kind) ?? 0) + n);
        for (const first of faults.firsts.values()) if (told++ < 24) process.stderr.write(`${book.name}, chapter ${at + 1}${editing ? '' : ', in print'}: ${first}\n`);
      }
    }
    const asWritten = hash || carets || text !== written ? build(written, false) : plain;
    if (hash) off.push(asWritten);
    if (text !== written) keeping++;
    if (carets) {
      const edited = build(written, true);
      const faults = caretFaults(edited, written);
      offsets += faults.offsets;
      none += faults.none;
      back += faults.back;
      if (faults.first) process.stderr.write(`${book.name}, chapter ${at + 1}: ${faults.first}\n`);
      // The lines' ranges, with the option and without it.
      for (const doc of [edited, asWritten]) {
        const own = letterFaults(doc, written);
        letters += own.letters;
        wrong += own.wrong;
        if (own.first) process.stderr.write(`${book.name}, chapter ${at + 1}: ${own.first}\n`);
      }
      const clicked = clickFaults(edited, written);
      clicks += clicked.clicks;
      astray += clicked.astray;
      unanswered += clicked.unanswered;
      if (clicked.first) process.stderr.write(`${book.name}, chapter ${at + 1}: ${clicked.first}\n`);
    }
  }
  process.stdout.write(`${book.name}: ${book.chapters.length} chapters (${keeping} hold spaces or blank lines the option keeps), ${differing} differing once cleaned${carets || opening ? `; ${offsets} offsets, ${none} without a caret, ${back} back on their line; ${letters} letters on their lines, ${wrong} not the source's; ${clicks} clicks on a caret, ${astray} astray, ${unanswered} unanswered` : ''}${spaces ? `; a space after every paragraph of ${spacedChapters} chapters moves ${moved}` : ''}${opening ? `; ${typedSpaces} spaces typed where a paragraph begins, ${unplaced} without a place, ${misread} chapters read otherwise` : ''}${placesAsked ? `; ${asked} characters of text${apart > 0 ? ` (and ${apart} a design prints in other words or an exercise draws or keeps for its answers)` : ''}, ${shared} with one place for the caret before and after${shared > 0 ? ` (${[...sharedKinds].map(([k, n]) => `${k} ${n}`).join(', ')})` : ''}` : ''}${hash ? `; layout hash ${vdtHash(off)}` : ''}\n`);
  return shared > 0 || differing > 0 || none > 0 || back > 0 || wrong > 0 || astray > 0 || moved > 0 || unplaced > 0 || misread > 0;
}

let failed = false;
for (const path of books) if (await checkBook(path)) failed = true;
process.exit(failed ? 1 : 0);
