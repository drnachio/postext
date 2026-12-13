/**
 * Code callouts after the parse (#2010): each listing with markers takes
 * the ordered list right after it as its explanation list (item `n.`
 * explains marker `n`), its markers and items become anchors
 * (`<id>-<n>`, `<id>-<n>-item`) when the listing has an id, and each
 * `:conum[n]` with no `of` cites the nearest listing with an id before it.
 */

import type { AnchorMark, CodeCallout, ContentBlock, InlineSpan } from '../types.js';
import type { CodeCalloutProblem } from './markers.js';
import { calloutNumbers } from './markers.js';

/** The anchor of marker `n` of listing `id`, and of its list item. */
export const conumAnchorId = (id: string, n: number): string => `${id}-${n}`;
export const conumItemAnchorId = (id: string, n: number): string => `${id}-${n}-item`;

const anchorAt = (anchorId: string, at: number, text?: string): AnchorMark => ({
  anchorId,
  ...(text !== undefined ? { text } : {}),
  sourceStart: at,
  sourceEnd: at,
  anchor: at,
  attach: 'after',
});

/** `:conum[n]` spans of `spans` citing `of` when they name no listing,
 *  linked to their marker. */
function citeListing(spans: InlineSpan[], of: string | undefined): InlineSpan[] {
  let changed = false;
  const out = spans.map((span) => {
    const conum = span.chip?.conum;
    if (!conum) return span;
    const listing = conum.of ?? of;
    if (!listing) return span;
    changed = true;
    return {
      ...span,
      chip: { ...span.chip!, conum: { ...conum, of: listing } },
      links: [...(span.links ?? []), { start: 0, end: span.text.length, href: `#${conumAnchorId(listing, conum.number)}` }],
    };
  });
  return changed ? out : spans;
}

/** Bind the explanation lists of `blocks`' listings (see the module
 *  comment), in place. */
export function bindCodeCallouts(blocks: ContentBlock[]): ContentBlock[] {
  if (!blocks.some((b) => b.code?.callouts || b.spans.some((s) => s.chip?.conum))) return blocks;
  let lastId: string | undefined;
  for (let i = 0; i < blocks.length; i++) {
    const b = blocks[i]!;
    if (b.spans.some((s) => s.chip?.conum)) b.spans = citeListing(b.spans, lastId);
    const code = b.code;
    const callouts = code?.callouts;
    if (!code || !callouts) continue;
    const id = code.attrs.id?.trim() || undefined;
    if (id) {
      callouts.id = id;
      lastId = id;
    }
    const numbers = calloutNumbers(code);
    const anchors: AnchorMark[] = [];
    if (id) {
      anchors.push(anchorAt(id, code.lineStarts[0] ?? b.sourceStart, code.title));
      for (const n of numbers) {
        const marker = callouts.markers.find((m) => m.numbers.includes(n))!;
        anchors.push(anchorAt(conumAnchorId(id, n), code.lineStarts[marker.line] ?? b.sourceStart, String(n)));
      }
    }
    if (anchors.length > 0) b.anchorMarks = [...(b.anchorMarks ?? []), ...anchors];
    if (numbers.length === 0) continue;
    // The ordered list right after the listing: its first level's items.
    const start = /^\s*-?\d+\s*$/.test(code.attrs.start ?? '') ? Number(code.attrs.start) : 1;
    const problems: CodeCalloutProblem[] = [...(callouts.problems ?? [])];
    const explained = new Set<number>();
    const list: Array<{ number: number; lines: number[] }> = [];
    let j = i + 1;
    const first = blocks[j];
    if (first?.type === 'listItem' && first.listKind === 'ordered' && (first.depth ?? 1) === 1) {
      for (; j < blocks.length; j++) {
        const item = blocks[j]!;
        if (item.type !== 'listItem') break;
        if ((item.depth ?? 1) > 1) continue;
        if (item.listKind !== 'ordered') break;
        const n = item.startNumber ?? explained.size + 1;
        const lines = callouts.markers.filter((m) => m.numbers.includes(n)).flatMap((m) => {
          const out: number[] = [];
          for (let k = m.line; k <= (m.lastLine ?? m.line); k++) out.push(k);
          return out;
        });
        item.codeCalloutItem = { number: n, lines, start, ...(id ? { id } : {}), list };
        list.push({ number: n, lines });
        if (id) item.anchorMarks = [...(item.anchorMarks ?? []), anchorAt(conumItemAnchorId(id, n), item.sourceMap[0] ?? item.sourceStart)];
        if (!numbers.includes(n)) problems.push({ problem: 'orphanItem', number: n });
        explained.add(n);
      }
      for (const n of numbers) if (!explained.has(n)) problems.push({ problem: 'missingItem', number: n });
    } else {
      problems.push({ problem: 'noList' });
    }
    if (problems.length > 0) callouts.problems = problems;
  }
  return citeLines(blocks);
}

/** Each `:conum[n]` with the lines its marker ends, for the "line 3" an
 *  edition without glyphs prints in its place (`show: 'lines'`). */
function citeLines(blocks: ContentBlock[]): ContentBlock[] {
  const listings = new Map<string, { start: number; markers: CodeCallout[] }>();
  for (const b of blocks) {
    const id = b.code?.callouts?.id;
    if (id) listings.set(id, { start: /^\s*-?\d+\s*$/.test(b.code!.attrs.start ?? '') ? Number(b.code!.attrs.start) : 1, markers: b.code!.callouts!.markers });
  }
  if (listings.size === 0) return blocks;
  for (const b of blocks) {
    for (const span of b.spans) {
      const conum = span.chip?.conum;
      const listing = conum?.of ? listings.get(conum.of) : undefined;
      if (!conum || !listing) continue;
      conum.lines = listing.markers.filter((m) => m.numbers.includes(conum.number)).flatMap((m) => {
        const out: number[] = [];
        for (let k = m.line; k <= (m.lastLine ?? m.line); k++) out.push(k);
        return out;
      });
      conum.start = listing.start;
    }
  }
  return blocks;
}
