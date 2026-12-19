// Markdown links on measured lines (EF-36).
//
// The parser records a link as a range of the spans it covers
// (`InlineSpan.links`) without splitting them, so measurement never sees it
// and the layout is exactly the link-free one. After a block is measured,
// its segments are walked against the text they were cut from and the
// target is stamped on every segment holding a linked character
// (`VDTLineSegment.href`), for the HTML and PDF backends to make live.
// Highlight marks (`VDTLineSegment.mark`), struck-through text
// (`VDTLineSegment.strike`) and underlined text (`VDTLineSegment.underline`)
// ride on the same ranges and are stamped here, and so do the glossary
// uses (`VDTLineSegment.gloss`, #1988).

import type { VDTLine, VDTLineSegment, VDTSegmentMark, VDTSegmentStrike } from '../vdt.js';
import type { InlineSpan } from '../parse/index.js';
import type { GlossaryUseMark } from '../types/structure/glossary.js';
import { writtenText } from './rtl/kashida.js';
import { SOFT_HYPHEN } from './types.js';
import { GEMINATE_DOT, endsInsideGeminate } from './geminate.js';
import { adjacentLinks, linkOrder, type LinkFaces, type LinkStart } from './adjacentLinks.js';
import { BREAKING_SPACE_RE } from './spaces.js';

/** Whitespace between words: the measurers split words at breaking
 *  whitespace only, and keep a no-break space inside the word it glues. */
const WHITESPACE = BREAKING_SPACE_RE;

/** Characters that take no room: soft hyphens, zero-width spaces and
 *  joiners, word joiners. The measurer may add or drop them. */
const INVISIBLE = new RegExp(`[${SOFT_HYPHEN}\\u200B-\\u200D\\u2060\\uFEFF]`);

/** Link target of each character of the spans' joined text; null when no
 *  span carries a link. The spans hold no `inserted` one (see
 *  {@link linkSegments}). */
function hrefsByChar(spans: readonly InlineSpan[]): (string | undefined)[] | null {
  if (!spans.some((s) => s.links?.some((l) => !l.mark && !l.strike && !l.underline && l.href !== ''))) return null;
  const out: (string | undefined)[] = [];
  for (const span of spans) {
    const base = out.length;
    for (let i = 0; i < span.text.length; i++) out.push(undefined);
    for (const link of span.links ?? []) {
      if (link.mark || link.strike || link.underline || link.href === '') continue;
      for (let i = Math.max(0, link.start); i < Math.min(span.text.length, link.end); i++) out[base + i] = link.href;
    }
  }
  return out;
}

/** The highlight mark (#888) of each character of the spans' joined text;
 *  null when none carries one. */
function marksByChar(spans: readonly InlineSpan[]): ({ style: string; id: number } | undefined)[] | null {
  if (!spans.some((s) => s.links?.some((l) => l.mark))) return null;
  const out: ({ style: string; id: number } | undefined)[] = [];
  for (const span of spans) {
    const base = out.length;
    for (let i = 0; i < span.text.length; i++) out.push(undefined);
    for (const link of span.links ?? []) {
      if (!link.mark) continue;
      for (let i = Math.max(0, link.start); i < Math.min(span.text.length, link.end); i++) out[base + i] = link.mark;
    }
  }
  return out;
}

/** The glossary use (#1988) of each character of the spans' joined text;
 *  null when none is one. */
function glossesByChar(spans: readonly InlineSpan[]): (GlossaryUseMark | undefined)[] | null {
  if (!spans.some((s) => s.links?.some((l) => l.gloss))) return null;
  const out: (GlossaryUseMark | undefined)[] = [];
  for (const span of spans) {
    const base = out.length;
    for (let i = 0; i < span.text.length; i++) out.push(undefined);
    for (const link of span.links ?? []) {
      if (!link.gloss) continue;
      for (let i = Math.max(0, link.start); i < Math.min(span.text.length, link.end); i++) out[base + i] = link.gloss;
    }
  }
  return out;
}

/** The struck-through (`~~…~~`, `key` `strike`) or underlined run
 *  (`++…++`, `underline`) of each character of the spans' joined text, by
 *  number; null when none is. */
function strikesByChar(spans: readonly InlineSpan[], key: 'strike' | 'underline' = 'strike'): (number | undefined)[] | null {
  if (!spans.some((s) => s.links?.some((l) => l[key]))) return null;
  const out: (number | undefined)[] = [];
  for (const span of spans) {
    const base = out.length;
    for (let i = 0; i < span.text.length; i++) out.push(undefined);
    for (const link of span.links ?? []) {
      const run = link[key];
      if (!run) continue;
      for (let i = Math.max(0, link.start); i < Math.min(span.text.length, link.end); i++) out[base + i] = run.id;
    }
  }
  return out;
}

/** The characters of the spans' joined text as written, where a
 *  character style set some of them in capitals (`InlineCharStyle.source`);
 *  null when none did. */
function sourcesByChar(spans: readonly InlineSpan[]): string[] | null {
  if (!spans.some((s) => s.charStyle?.source !== undefined)) return null;
  const out: string[] = [];
  for (const span of spans) {
    const source = span.charStyle?.source;
    const written = source !== undefined && source.length === span.text.length ? source : span.text;
    for (let i = 0; i < span.text.length; i++) out.push(written[i]!);
  }
  return out;
}

/**
 * Stamp the Markdown link targets of `spans` on the segments of `lines`
 * measured from them. The segments are matched character by character
 * against the spans' text — skipping the whitespace a line break swallows,
 * the soft hyphens and zero-width break opportunities the measurer inserted
 * and the hyphen a break adds — and a
 * segment holding any linked character takes that link's `href` (a word
 * glued to the link text, like its closing full stop, is part of the link
 * area). A segment covering distinct destinations is split at the
 * next target after line breaking, conserving the measured extent.
 * Characters the layout added (`inserted`: the 《》 of
 * `cjk.bookTitleMark: 'brackets'`, which are spans, and a warichu note's
 * brackets, which the composer adds and no span holds) are no character of
 * the text: their spans and segments are passed over, and never linked.
 * Returns `lines` itself when nothing is linked, or when the segments
 * cannot be matched (the block then simply has no live links).
 */
export function linkSegments(lines: VDTLine[], spans: readonly InlineSpan[], faces?: LinkFaces): VDTLine[] {
  // Single pass over spans to detect any feature stamped here (#2342):
  // ~99% of blocks carry none and exit immediately without allocating.
  let hasInserted = false;
  let hasHref = false;
  let hasMark = false;
  let hasStrike = false;
  let hasUnder = false;
  let hasGloss = false;
  let hasSource = false;
  for (let i = 0; i < spans.length; i++) {
    const s = spans[i]!;
    if (s.inserted) { hasInserted = true; continue; }
    if (s.charStyle?.source !== undefined) hasSource = true;
    const links = s.links;
    if (links) {
      for (let j = 0; j < links.length; j++) {
        const l = links[j]!;
        if (l.mark) hasMark = true;
        if (l.strike) hasStrike = true;
        if (l.underline) hasUnder = true;
        if (l.gloss) hasGloss = true;
        if (!l.mark && !l.strike && !l.underline && l.href !== '') hasHref = true;
      }
    }
  }
  if (!hasHref && !hasMark && !hasStrike && !hasUnder && !hasGloss && !hasSource) return lines;
  const written = hasInserted ? spans.filter((s) => !s.inserted) : spans;
  const hrefs = hasHref ? (hrefsByChar(written) ?? []) : [];
  // Highlight marks (#888) ride on the link ranges and are stamped here
  // too (`VDTLineSegment.mark`).
  const marks = hasMark ? marksByChar(written) : null;
  // So does struck-through text (`VDTLineSegment.strike`).
  const strikes = hasStrike ? strikesByChar(written) : null;
  // And underlined text (`VDTLineSegment.underline`).
  const unders = hasUnder ? strikesByChar(written, 'underline') : null;
  // And the glossary uses (`VDTLineSegment.gloss`, #1988).
  const glosses = hasGloss ? glossesByChar(written) : null;
  // And, where a character style set words in capitals, the letters as
  // written (`VDTLineSegment.sourceText`).
  const sources = hasSource ? sourcesByChar(written) : null;
  const text = written.map((s) => s.text).join('');
  // Each mark's first and last character in the text.
  const markEdges = new Map<number, { first: number; last: number }>();
  marks?.forEach((m, i) => {
    if (!m) return;
    const e = markEdges.get(m.id);
    if (e) e.last = i;
    else markEdges.set(m.id, { first: i, last: i });
  });
  let p = 0;
  const same = (a: string, b: string) => a === b || a.toLowerCase() === b.toLowerCase();
  /** The mark of the chunk last consumed (see {@link consume}). */
  let chunkMark: VDTSegmentMark | undefined;
  /** The struck-through and the underlined characters of the chunk last
   *  consumed. */
  let chunkStrike: VDTSegmentStrike | undefined;
  let chunkUnder: VDTSegmentStrike | undefined;
  /** The glossary use of the chunk last consumed: its first one, with the
   *  characters it covers when not all. */
  let chunkGloss: (GlossaryUseMark & { from?: number; to?: number }) | undefined;
  /** The chunk last consumed as written (see {@link sourcesByChar}). */
  let chunkSource = '';
  /** The first run of a chunk's characters of `byChar` (struck through or
   *  underlined): fed each matched character, it gives the chunk's
   *  {@link VDTSegmentStrike}. */
  const runOf = (byChar: readonly (number | undefined)[] | null) => {
    let from = -1;
    let to = -1;
    let id = -1;
    return {
      add(at: number, i: number): void {
        const s = byChar?.[at];
        if (s === undefined || (id >= 0 && (s !== id || to !== i))) return;
        if (id < 0) {
          id = s;
          from = i;
        }
        to = i + 1;
      },
      done(length: number): VDTSegmentStrike | undefined {
        return id >= 0 ? { id, ...(from > 0 || to < length ? { from, to } : {}) } : undefined;
      },
    };
  };

  /** Consume `chunk` from the text; its first link target, `null` when it
   *  does not match. Sets {@link chunkMark} to the chunk's highlight mark:
   *  the first one it holds, with the characters it covers when not all. */
  let targets: LinkStart[] | undefined;
  const consume = (chunk: string): string | undefined | null => {
    while (p < text.length && WHITESPACE.test(text[p]!) && !WHITESPACE.test(chunk[0] ?? '')) p++;
    let href: string | undefined;
    targets = undefined;
    chunkMark = undefined;
    chunkStrike = undefined;
    chunkUnder = undefined;
    chunkGloss = undefined;
    chunkSource = '';
    // The first run of struck and of underlined characters of the chunk.
    const struck = runOf(strikes);
    const underlined = runOf(unders);
    let markFrom = -1;
    let markTo = -1;
    let markId = -1;
    let glossFrom = -1;
    let glossTo = -1;
    for (let i = 0; i < chunk.length; i++) {
      const c = chunk[i]!;
      while (p < text.length && INVISIBLE.test(text[p]!) && text[p] !== c) p++;
      if (p < text.length && same(text[p]!, c)) {
        const target = hrefs[p];
        if (target !== undefined) {
          if (href === undefined) href = target;
          else if ((targets?.[targets.length - 1]?.href ?? href) !== target) {
            targets ??= [{ at: 0, href }];
            targets.push({ at: i, href: target });
          }
        }
        const g = glosses?.[p];
        if (g && (!chunkGloss || g.n === chunkGloss.n)) {
          if (!chunkGloss) {
            chunkGloss = g;
            glossFrom = i;
          }
          glossTo = i + 1;
        }
        struck.add(p, i);
        underlined.add(p, i);
        if (sources) chunkSource += sources[p]!;
        const m = marks?.[p];
        if (m && (markId < 0 || m.id === markId)) {
          if (markId < 0) {
            markId = m.id;
            markFrom = i;
            const edges = markEdges.get(m.id)!;
            chunkMark = { style: m.style, id: m.id, ...(edges.first === p ? { start: true as const } : {}) };
          }
          markTo = i + 1;
          if (markEdges.get(m.id)!.last === p) chunkMark!.end = true;
        }
        p++;
        continue;
      }
      // A break opportunity the measurer inserted (a zero-width space
      // inside a URL), or the hyphen a break (dictionary or emergency
      // split) adds.
      if (INVISIBLE.test(c)) {
        if (sources) chunkSource += c;
        continue;
      }
      if (c === '-' && i === chunk.length - 1) {
        if (sources) chunkSource += c;
        // The hyphen of a break inside an `l·l` stands for the middle dot.
        if (text[p] === GEMINATE_DOT && endsInsideGeminate(text.slice(p - 1, p + 1))) p++;
        continue;
      }
      return null;
    }
    if (chunkMark && (markFrom > 0 || markTo < chunk.length)) {
      chunkMark.from = markFrom;
      chunkMark.to = markTo;
    }
    if (chunkGloss && (glossFrom > 0 || glossTo < chunk.length)) chunkGloss = { ...chunkGloss, from: glossFrom, to: glossTo };
    chunkStrike = struck.done(chunk.length);
    chunkUnder = underlined.done(chunk.length);
    return href;
  };

  const out: VDTLine[] = [];
  let changed = false;
  for (const line of lines) {
    // A line that opens with the hyphen of the compound the line before
    // broke at, repeated (`repeatHyphen`): that hyphen is not in the text.
    let lead = line.repeatedHyphen === true;
    if (!line.segments || line.segments.length === 0) {
      if (consume(lead && line.text.startsWith('-') ? line.text.slice(1) : line.text) === null) return lines;
      out.push(line);
      continue;
    }
    let lineChanged = false;
    const segments: VDTLineSegment[] = [];
    for (const seg of line.segments) {
      if (seg.inserted || seg.leader) {
        segments.push(seg);
        continue;
      }
      if (seg.kind === 'space') {
        while (p < text.length && WHITESPACE.test(text[p]!)) p++;
        segments.push(seg);
        continue;
      }
      // A word's text as written: without the tatweels kashida inserted.
      const written = writtenText(seg);
      const skip = lead && written.startsWith('-') ? 1 : 0;
      lead = false;
      const href = consume(written.slice(skip));
      if (href === null) return lines;
      const mark = chunkMark ? markOf(chunkMark, skip, written === seg.text) : undefined;
      const strike = chunkStrike ? markOf(chunkStrike, skip, written === seg.text) : undefined;
      const underline = chunkUnder ? markOf(chunkUnder, skip, written === seg.text) : undefined;
      // A word set in capitals reads as written; only where the text is
      // the one painted (no tatweel, no repeated hyphen).
      const sourceText = sources && skip === 0 && written === seg.text && chunkSource.length === seg.text.length && chunkSource !== seg.text ? chunkSource : undefined;
      const gloss = chunkGloss ? markOf(chunkGloss, skip, written === seg.text) : undefined;
      if (href === undefined && !mark && !strike && !underline && sourceText === undefined && !gloss) {
        segments.push(seg);
        continue;
      }
      const tagged = { ...seg, ...(href !== undefined ? { href } : {}), ...(mark ? { mark } : {}), ...(strike ? { strike } : {}), ...(underline ? { underline } : {}), ...(sourceText !== undefined ? { sourceText } : {}), ...(gloss ? { gloss } : {}) };
      if (targets && seg.kind === 'text') adjacentLinks(segments, tagged, targets, skip, faces);
      else segments.push(tagged);
      lineChanged = true;
    }
    if (segments.length !== line.segments.length) {
      const split = { ...line, segments };
      const order = linkOrder(segments);
      if (order) split.order = order;
      else delete split.order;
      out.push(split);
    } else out.push(lineChanged ? { ...line, segments } : line);
    if (lineChanged) changed = true;
  }
  return changed ? out : lines;
}

/** A segment's mark from its chunk's: the characters it covers counted in
 *  the segment's text (past the `skip` of a repeated hyphen), dropped when
 *  the text is not the one written (tatweels inserted). */
function markOf<T extends { from?: number; to?: number }>(m: T, skip: number, plain: boolean): T {
  if (m.from === undefined) return m;
  if (!plain) {
    const rest = { ...m };
    delete rest.from;
    delete rest.to;
    return rest;
  }
  return { ...m, from: m.from + skip, to: (m.to ?? 0) + skip };
}
