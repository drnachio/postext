// An existing word segment can contain several destinations. Partition
// the measured advance after line breaking. Ordinary single-target words
// keep all adjacent punctuation and take no extra measurement.
import { letterEdges } from '../geometry/chipLetters.js';
import { segmentLetters } from '../geometry/segmentLetters.js';
import type { VDTBlock, VDTLineSegment } from '../vdt.js';
import { visualOrder } from '../writing/bidi.js';
import { sliceRuns } from './rtl/bidiLines.js';

export type LinkFaces = Pick<VDTBlock, 'fontString' | 'boldFontString' | 'italicFontString' | 'boldItalicFontString'>;
export interface LinkStart { at: number; href: string }

function clipped<T extends { from?: number; to?: number }>(source: T, a: number, b: number, n: number): T | undefined {
  const from = Math.max(a, source.from ?? 0);
  const to = Math.min(b, source.to ?? n);
  if (from >= to) return undefined;
  const cut = { ...source };
  if (from === a && to === b) {
    delete cut.from;
    delete cut.to;
  } else {
    cut.from = from - a;
    cut.to = to - a;
  }
  if ('start' in cut && from > (source.from ?? 0)) delete cut.start;
  if ('end' in cut && to < (source.to ?? n)) delete cut.end;
  return cut;
}

export function adjacentLinks(
  out: VDTLineSegment[], seg: VDTLineSegment, starts: readonly LinkStart[], skip: number, faces?: LinkFaces,
): void {
  const n = seg.text.length;
  const font = faces ? segmentLetters(faces, seg, n, false, seg.lang)?.font : seg.fontString;
  const edges = font ? letterEdges(seg.lang, seg.text, font, seg.width) : null;
  let a = 0;
  let x = 0;
  let added = 0;
  for (let i = 0; i < starts.length; i++) {
    const next = starts[i + 1];
    let b = next ? next.at + skip + added : n;
    while (next && seg.kashida && added < seg.kashida.length && seg.kashida[added]! < b) {
      added++;
      b++;
    }
    const end = next ? Math.max(x, Math.min(seg.width, edges?.[b] ?? seg.width * b / n)) : seg.width;
    const piece: VDTLineSegment = { ...seg, text: seg.text.slice(a, b), width: end - x, href: starts[i]!.href };
    if (seg.sourceText) piece.sourceText = seg.sourceText.slice(a, b);
    if (seg.runs) {
      const runs = sliceRuns(seg.runs, a, b);
      if (runs) piece.runs = runs;
      else delete piece.runs;
    }
    if (seg.kashida) {
      const ids = seg.kashida.filter((k) => k >= a && k < b).map((k) => k - a);
      if (ids.length) piece.kashida = ids;
      else delete piece.kashida;
    }
    for (const key of ['mark', 'strike', 'underline', 'gloss'] as const) {
      const original = seg[key];
      if (!original) continue;
      const cut = clipped(original, a, b, n);
      if (cut) Object.assign(piece, { [key]: cut });
      else delete piece[key];
    }
    out.push(piece);
    x = end;
    a = b;
  }
}

export function linkOrder(segments: readonly VDTLineSegment[]): number[] | undefined {
  const order = visualOrder(segments.map((s) => s.level ?? (s.rtl ? 1 : 0)));
  return order.some((k, i) => k !== i) ? order : undefined;
}
