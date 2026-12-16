// Struck-through (`~~…~~`) and underlined (`++…++`) text in the reflowable
// rendition: which characters of a segment, and which spaces between its
// words, go inside the `<s>` and the `<u>`.

import type { VDTLineSegment } from 'postext';
import type { Format } from './model.js';

/** The lines a segment's characters may carry: through them (`~~…~~`)
 *  and under them (`++…++`). */
export const RULES = ['strike', 'underline'] as const;
type Rule = (typeof RULES)[number];

/** Whether the space at `i` lies between two words of one struck-through
 *  (`VDTLineSegment.strike`) or underlined run (`underline`). */
export function ruledSpace(segs: readonly VDTLineSegment[], i: number, key: Rule): boolean {
  let a = i - 1;
  while (a >= 0 && segs[a]!.kind === 'space') a--;
  let b = i + 1;
  while (b < segs.length && segs[b]!.kind === 'space') b++;
  const before = segs[a]?.[key];
  const after = segs[b]?.[key];
  if (!before || !after || before.id !== after.id) return false;
  // The run goes on through the end of the word before and from the start
  // of the word after.
  return (before.to === undefined || before.to >= segs[a]!.text.length) && !after.from;
}

/** Whether the space at `i` lies between two words of one highlight mark
 *  (`VDTLineSegment.mark`, #2273): the mark's style and id, so multi-word
 *  marks stay one `<mark>` while adjacent marks stay apart. */
export function markSpace(segs: readonly VDTLineSegment[], i: number): Format['mark'] {
  let a = i - 1;
  while (a >= 0 && segs[a]!.kind === 'space') a--;
  let b = i + 1;
  while (b < segs.length && segs[b]!.kind === 'space') b++;
  const before = segs[a]?.mark;
  const after = segs[b]?.mark;
  if (!before || !after || before.id !== after.id) return undefined;
  if ((before.to !== undefined && before.to < segs[a]!.text.length) || after.from) return undefined;
  return { style: before.style, id: before.id };
}

/** True when `seg` is a synthesised small-caps lowercase run from `expandSmallCaps`
 *  (uppercase letters scaled to 0.7 × `basePx`, with no script, baseline shift,
 *  footnote, caption label, character style, warichu or tcy modifier, #2279). */
export function isSynthSmallCaps(seg: VDTLineSegment, text: string, basePx: number | undefined, segPx: number): boolean {
  if (!basePx || basePx <= 0 || !seg.fontString || seg.fontString.includes('small-caps')) return false;
  if (seg.script || seg.baselineShift !== undefined || seg.captionLabel || seg.footnoteId !== undefined || seg.sideMarker || seg.warichu || seg.tcy || seg.charStyle) return false;
  if (text !== text.toUpperCase() || text === text.toLowerCase()) return false;
  return Math.abs(segPx / basePx - 0.7) < 0.02;
}

/** Which characters of `text` (the part of `seg`'s text from `start`)
 *  are struck, underlined, highlighted or a glossary use's words: all of
 *  them, or `from`–`to` (a full stop glued to the run stays out). A span
 *  over the whole text puts its flag on `fmt` and makes no pieces; else
 *  the pieces, each with its flags. */
export function ruledPieces(seg: VDTLineSegment, text: string, start: number, fmt: Format): [string, Format][] | undefined {
  const ruled: { key: Rule | 'gloss' | 'mark'; from: number; to: number }[] = RULES.flatMap((key) => {
    const r = seg[key];
    const from = Math.max(0, (r?.from ?? 0) - start);
    const to = Math.min(text.length, (r?.to ?? seg.text.length) - start);
    return r && from < to ? [{ key, from, to }] : [];
  });
  // A glossary use's element (#1988) leaves a full stop glued to its words
  // out too.
  const gloss = fmt.gloss;
  if (gloss && seg.gloss?.from !== undefined) {
    delete fmt.gloss;
    const from = Math.max(0, seg.gloss.from - start);
    const to = Math.min(text.length, (seg.gloss.to ?? seg.text.length) - start);
    if (from < to) ruled.push({ key: 'gloss', from, to });
  }
  // A highlight mark (`:mark[…]`, #2273) leaves glued punctuation out too.
  const mark = fmt.mark;
  if (mark && (seg.mark?.from !== undefined || seg.mark?.to !== undefined)) {
    delete fmt.mark;
    const from = Math.max(0, (seg.mark.from ?? 0) - start);
    const to = Math.min(text.length, (seg.mark.to ?? seg.text.length) - start);
    if (from < to) ruled.push({ key: 'mark', from, to });
  }
  const set = (f: Format, key: Rule | 'gloss' | 'mark'): void => {
    if (key === 'gloss') f.gloss = gloss;
    else if (key === 'mark') f.mark = mark;
    else f[key] = true;
  };
  if (ruled.length === 0) return undefined;
  if (ruled.every((r) => r.from <= 0 && r.to >= text.length)) {
    for (const r of ruled) set(fmt, r.key);
    return undefined;
  }
  const cuts = [...new Set([0, text.length, ...ruled.flatMap((r) => [r.from, r.to]).filter((c) => c > 0 && c < text.length)])].sort((a, b) => a - b);
  const out: [string, Format][] = [];
  for (let c = 0; c + 1 < cuts.length; c++) {
    const [a, b] = [cuts[c]!, cuts[c + 1]!];
    const f: Format = { ...fmt };
    for (const r of ruled) if (r.from <= a && b <= r.to) set(f, r.key);
    out.push([text.slice(a, b), f]);
  }
  return out;
}
