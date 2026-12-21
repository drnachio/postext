/**
 * Chinese annotations in the PDF (#193, #194, #195): the marks the layout
 * set on a line (`VDTLine.marks`) drawn as vector artifacts (`Artifact
 * /Layout`, so copied text stays clean), a ruby base's reading and a
 * warichu note's rows as text. In a tagged render the reading goes in an
 * `RT` element beside its base's `RB` under one `Ruby`, and a note's rows
 * in the `WT` of a `Warichu`, in reading order (upper row first). A
 * character's kanbun marks (#430) are painted with its text: the line's
 * `/ActualText` reads the 送り仮名 after the character (`學ビテ`) and
 * leaves the 返り点 and the 竪点 out, as reading-order marks. Geometry
 * is the layout's, in the flow frame of the line: on a vertical page it is
 * drawn inside the page's flow transform, as the text is.
 */

import {
  appendBezierCurve,
  closePath,
  fill,
  lineTo,
  moveTo,
  popGraphicsState,
  pushGraphicsState,
  setFillingColor,
  setLineWidth,
  setStrokingColor,
  stroke,
  type Color,
  type PDFFont,
  type PDFOperator,
} from 'pdf-lib';
import { bandOutline, dashedPieces } from 'postext';
import type { VDTAnnotationRun, VDTKunten, VDTLine, VDTLineHighlight, VDTLineMark, VDTLineSegment, VDTRuby, VDTWarichu } from 'postext';
import { withSegmentLanguage } from '../../shapingLanguage.js';
import { parseFontString } from '../../fontString.js';
import type { FontCache } from '../../fontCache.js';
import { type LineTextState, type PageCtx, alphaOf, alphaStateOp, beginActualTextSpan, colorFromHex, drawTextPx, endActualTextSpan, fillOutlinePx, setTrackingPx } from '../primitives.js';
import { tagArtifact, tagContent, type StructElem } from '../structure/tagging.js';

/** A sesame dot (﹅): a lens `size` long and 0.3 of it wide,
 *  leaning a third of a right angle (as the canvas draws it). Two
 *  quadratic curves, each `[start, control, end]`. On a vertical page
 *  (`vertical`) the lens turns a quarter turn back against the flow's, so
 *  it stands on the sheet as in horizontal text: U+FE45 has no vertical
 *  form. */
function sesameCurves(size: number, vertical: boolean): { x: number; y: number }[][] {
  const l = size / 2;
  const w = size * 0.6;
  const a = -Math.PI / 6 - (vertical ? Math.PI / 2 : 0);
  const rot = (x: number, y: number) => ({ x: x * Math.cos(a) - y * Math.sin(a), y: x * Math.sin(a) + y * Math.cos(a) });
  return [
    [rot(0, -l), rot(w, 0), rot(0, l)],
    [rot(0, l), rot(-w, 0), rot(0, -l)],
  ];
}

/** A circle as four cubic curves around `(cx, cy)` (pt). */
function circleOps(cx: number, cy: number, r: number): PDFOperator[] {
  const k = 0.5522847498 * r;
  return [
    moveTo(cx + r, cy),
    appendBezierCurve(cx + r, cy + k, cx + k, cy + r, cx, cy + r),
    appendBezierCurve(cx - k, cy + r, cx - r, cy + k, cx - r, cy),
    appendBezierCurve(cx - r, cy - k, cx - k, cy - r, cx, cy - r),
    appendBezierCurve(cx + k, cy - r, cx + r, cy - k, cx + r, cy),
    closePath(),
  ];
}

/** The operators of one mark (pt, the page's frame), filled or stroked. */
function markOps(ctx: PageCtx, m: VDTLineMark, xPx: number, yPx: number): { ops: PDFOperator[]; filled: boolean } {
  const { scale, pageHeightPt } = ctx;
  const X = (px: number) => px * scale;
  const Y = (px: number) => pageHeightPt - px * scale;
  const cx = xPx + m.x;
  const cy = yPx + m.y;
  switch (m.kind) {
    case 'dot':
    case 'circle': {
      const r = (m.size ?? 0) / 2;
      return { ops: circleOps(X(cx), Y(cy), (m.open ? Math.max(0, r - m.thickness / 2) : r) * scale), filled: !m.open };
    }
    case 'sesame': {
      const [a, b] = sesameCurves(m.size ?? 0, !!ctx.vertical);
      const P = (q: { x: number; y: number }) => ({ x: X(cx + q.x), y: Y(cy + q.y) });
      const cubic = (p0: { x: number; y: number }, q: { x: number; y: number }, p2: { x: number; y: number }): PDFOperator => {
        const c1 = { x: p0.x + (2 / 3) * (q.x - p0.x), y: p0.y + (2 / 3) * (q.y - p0.y) };
        const c2 = { x: p2.x + (2 / 3) * (q.x - p2.x), y: p2.y + (2 / 3) * (q.y - p2.y) };
        return appendBezierCurve(c1.x, c1.y, c2.x, c2.y, p2.x, p2.y);
      };
      const a0 = P(a![0]!);
      return {
        ops: [moveTo(a0.x, a0.y), cubic(a0, P(a![1]!), P(a![2]!)), cubic(P(b![0]!), P(b![1]!), P(b![2]!)), closePath()],
        filled: !m.open,
      };
    }
    case 'line':
      return { ops: [moveTo(X(cx), Y(cy)), lineTo(X(cx + (m.length ?? 0)), Y(cy))], filled: false };
    case 'dashed': {
      // Each dash a filled bar, as the canvas fills them.
      const half = m.thickness / 2;
      const ops: PDFOperator[] = [];
      for (const p of dashedPieces(m, xPx)) {
        ops.push(moveTo(X(p.x), Y(cy - half)), lineTo(X(p.x + p.length), Y(cy - half)), lineTo(X(p.x + p.length), Y(cy + half)), lineTo(X(p.x), Y(cy + half)), closePath());
      }
      return { ops, filled: true };
    }
    case 'double': {
      const half = (m.gap ?? 0) / 2;
      const end = cx + (m.length ?? 0);
      return {
        ops: [moveTo(X(cx), Y(cy - half)), lineTo(X(end), Y(cy - half)), moveTo(X(cx), Y(cy + half)), lineTo(X(end), Y(cy + half))],
        filled: false,
      };
    }
    case 'dotted': {
      // The dots of the line (as the canvas sets them, `dottedCentres`).
      const size = m.size ?? 0;
      const span = Math.max(0, (m.length ?? 0) - size);
      const gap = m.gap ?? 0;
      const count = gap > 0 ? Math.round(span / gap) : 0;
      const ops: PDFOperator[] = [];
      for (let i = 0; i <= count; i++) {
        const x = cx + size / 2 + (count > 0 ? (span * i) / count : span / 2);
        ops.push(...circleOps(X(x), Y(cy), (size / 2) * scale));
      }
      return { ops, filled: true };
    }
    case 'wavy': {
      const length = m.length ?? 0;
      const wl = m.wavelength ?? 4;
      const amp = (m.amplitude ?? 1) / 2;
      const steps = Math.max(2, Math.ceil((length / wl) * 12));
      const ops: PDFOperator[] = [];
      for (let i = 0; i <= steps; i++) {
        const s = (length * i) / steps;
        const x = X(cx + s);
        const y = Y(cy + amp * Math.sin((2 * Math.PI * s) / wl));
        ops.push(i === 0 ? moveTo(x, y) : lineTo(x, y));
      }
      return { ops, filled: false };
    }
  }
}

/** The colour of a band at its opacity: translucent where the PDF allows
 *  transparency, as it prints over white paper under PDF/X-1a, which has no
 *  transparency (`colorFromHex` flattens there), a tint of an authored spot or process
 *  mix when the colour is one. */
function bandColor(ctx: PageCtx, b: VDTLineHighlight): Color {
  const opacity = b.opacity ?? 1;
  if (!(opacity < 1)) return colorFromHex(b.color, ctx.colorSpace);
  const alpha = Math.round(Math.max(0, opacity) * 255).toString(16).padStart(2, '0');
  return colorFromHex(`${b.color.slice(0, 7)}${alpha}`, ctx.colorSpace);
}

/** A rough band's outline (`bandOutline`, the canvas's), its quadratic
 *  curves raised to cubic ones, filled. */
function fillRoughBand(ctx: PageCtx, b: VDTLineHighlight, line: VDTLine, color: Color): void {
  const { scale, pageHeightPt } = ctx;
  const X = (px: number) => px * scale;
  const Y = (px: number) => pageHeightPt - px * scale;
  const ops: PDFOperator[] = [];
  let at = { x: 0, y: 0 };
  for (const c of bandOutline(b, line.bbox.x, line.baseline)) {
    if (c.op === 'Z') {
      ops.push(closePath());
      continue;
    }
    if (c.op === 'Q') {
      const c1 = { x: at.x + (2 / 3) * (c.cx - at.x), y: at.y + (2 / 3) * (c.cy - at.y) };
      const c2 = { x: c.x + (2 / 3) * (c.cx - c.x), y: c.y + (2 / 3) * (c.cy - c.y) };
      ops.push(appendBezierCurve(X(c1.x), Y(c1.y), X(c2.x), Y(c2.y), X(c.x), Y(c.y)));
    } else ops.push(c.op === 'M' ? moveTo(X(c.x), Y(c.y)) : lineTo(X(c.x), Y(c.y)));
    at = { x: c.x, y: c.y };
  }
  const alpha = alphaOf(color);
  const gs = alpha < 1 ? alphaStateOp(ctx, alpha) : null;
  ctx.page.pushOperators(pushGraphicsState(), ...(gs ? [gs] : []), setFillingColor(color), ...ops, fill(), popGraphicsState());
}

/** Draw the highlight bands of a line (`VDTLine.highlights`, `:mark[…]`,
 *  #888) as artifacts, under its text: called before the line is
 *  painted. */
export function paintLineHighlights(ctx: PageCtx, line: VDTLine): void {
  const bands = line.highlights;
  if (!bands || bands.length === 0) return;
  tagArtifact(ctx, { type: 'Layout' });
  for (const b of bands) {
    const color = bandColor(ctx, b);
    if (b.rough) {
      fillRoughBand(ctx, b, line, color);
      continue;
    }
    fillOutlinePx(ctx, {
      x: line.bbox.x + b.x,
      y: line.baseline + b.y,
      width: b.width,
      height: b.height,
      radii: [b.radiusLeft, b.radiusRight, b.radiusRight, b.radiusLeft],
    }, color);
  }
}

/** Draw the marks of a line (`VDTLine.marks`) as artifacts, in `ink`
 *  unless a mark has its own colour. */
export function paintLineMarks(ctx: PageCtx, line: VDTLine, ink: Color): void {
  const marks = line.marks;
  if (!marks || marks.length === 0) return;
  // An underline's piece under a link gives way to the link's own line.
  const linkLines = ctx.links !== undefined && ctx.links.underline !== 'none';
  tagArtifact(ctx, { type: 'Layout' });
  for (const m of marks) {
    if (m.underLink && linkLines) continue;
    paintMark(ctx, m, line.bbox.x, line.baseline, m.color ? colorFromHex(m.color, ctx.colorSpace) : ink);
  }
}

/** Draw one mark from `(xPx, yPx)` (px, flow frame) in `color`. */
function paintMark(ctx: PageCtx, m: VDTLineMark, xPx: number, yPx: number, color: Color): void {
  const { ops, filled } = markOps(ctx, m, xPx, yPx);
  const alpha = alphaOf(color);
  const gs = alpha < 1 ? alphaStateOp(ctx, filled ? alpha : 1, filled ? 1 : alpha) : null;
  ctx.page.pushOperators(
    pushGraphicsState(),
    ...(gs ? [gs] : []),
    filled ? setFillingColor(color) : setStrokingColor(color),
    ...(filled ? [] : [setLineWidth(Math.max(0.01, m.thickness * ctx.scale))]),
    ...ops,
    filled ? fill() : stroke(),
    popGraphicsState(),
  );
}

/** A text colour as a hex (a body block's) or as resolved (a resource
 *  line's, #429). */
type TextColor = string | Color;

/** Paint text runs from `x` on `baseline` (px) in `textColor`, each in its
 *  run's face (the block's when the cache has none) and its own colour
 *  when it has one. On a vertical page they go down the column through the
 *  vertical painter, a zhuyin tone mark standing upright in its cell
 *  (`VDTAnnotationRun.upright`). */
function paintRuns(
  ctx: PageCtx,
  runs: readonly VDTAnnotationRun[],
  x: number,
  baseline: number,
  textColor: TextColor,
  fontCache: FontCache,
  fallback: PDFFont,
): void {
  for (const run of runs) {
    const font = fontCache.get(run.fontString) ?? fallback;
    const size = parseFontString(run.fontString)?.sizePx ?? 0;
    if (!(size > 0)) continue;
    const ink = run.color ?? textColor;
    const color = typeof ink === 'string' ? colorFromHex(ink, ctx.colorSpace) : ink;
    drawTextPx(ctx, run.text, x + run.dx, baseline + run.dy, font, size, color, undefined, undefined, run.upright && ctx.vertical ? 'upright' : undefined);
  }
}

/** Paint the readings of a chip's ruby words (`VDTChip.readings`, #1244)
 *  from the chip box's left edge `x`, as real text: a pupil reads them over
 *  a blank. */
export function paintChipReadings(
  ctx: PageCtx,
  runs: readonly VDTAnnotationRun[],
  x: number,
  baseline: number,
  textColor: TextColor,
  fontCache: FontCache,
  fallback: PDFFont,
): void {
  paintRuns(ctx, runs, x, baseline, textColor, fontCache, fallback);
}

/** A base owns its Ruby in logical order even when a link ends before
 *  the pronunciation is painted. Keep the resolved position and colour
 *  for this line only. */
export interface LineReading {
  ruby: VDTRuby;
  x: number;
  color: TextColor;
  lang: string | undefined;
  owner: StructElem | undefined;
}

/** The base replacement must end on a base glyph. A reading inside it
 *  can shorten the line in Poppler or repeat its suffix in MuPDF (#2530).
 *  The following span adds no plain text. Each RT keeps its pronunciation
 *  for a consumer walking the structure tree. */
export function paintLineReadings(
  ctx: PageCtx,
  readings: readonly LineReading[],
  state: LineTextState,
  fontCache: FontCache,
  fallback: PDFFont,
  tracking: number,
  languageMode: 'body' | 'resource',
): void {
  beginActualTextSpan(ctx, '', state);
  if (tracking !== 0) setTrackingPx(ctx, 0);
  for (const { ruby, x, color, lang, owner } of readings) {
    if (owner) tagContent(ctx, owner.child('RT', { actualText: ruby.text }));
    else tagArtifact(ctx, { type: 'Layout' });
    withSegmentLanguage(lang, () => {
      paintRuns(ctx, ruby.runs, x, state.baselinePx, ruby.color ?? color, fontCache, fallback);
    }, languageMode === 'body');
  }
  if (tracking !== 0) setTrackingPx(ctx, tracking);
  endActualTextSpan(ctx, state);
}

/**
 * Paint a character's kanbun marks (返り点, 送り仮名, 竪点) from its
 * segment's `x`. In a tagged render they join `elem`, the character's
 * text element, inside the line's `/ActualText` (see the module comment).
 */
export function paintKunten(
  ctx: PageCtx,
  kunten: VDTKunten,
  x: number,
  baseline: number,
  textColor: TextColor,
  fontCache: FontCache,
  fallback: PDFFont,
  elem: StructElem | undefined,
): void {
  if (elem) tagContent(ctx, elem);
  else tagArtifact(ctx, { type: 'Layout' });
  const ink = kunten.color ?? textColor;
  paintRuns(ctx, kunten.runs, x, baseline, ink, fontCache, fallback);
  const t = kunten.tate;
  if (t) paintMark(ctx, { kind: 'line', x: t.dx, y: t.dy, length: t.length, thickness: t.thickness }, x, baseline, typeof ink === 'string' ? colorFromHex(ink, ctx.colorSpace) : ink);
}

/**
 * Paint a warichu note's rows from its segment's `x`, the upper row first.
 * In a tagged render they go in the `WT` of a `Warichu` under `elem`.
 */
export function paintWarichu(
  ctx: PageCtx,
  warichu: VDTWarichu,
  x: number,
  baseline: number,
  textColor: TextColor,
  fontCache: FontCache,
  fallback: PDFFont,
  elem: StructElem | undefined,
): void {
  if (elem) tagContent(ctx, elem.child('Warichu').child('WT'));
  paintRuns(ctx, warichu.runs, x, baseline, warichu.color ?? textColor, fontCache, fallback);
}

/**
 * Paint a footnote marker set in the line gap (`VDTLineSegment.sideMarker`,
 * JLReq §4.2.3) from its segment's `x`. It is the marker's text: in a
 * tagged render it joins the content the caller tagged (the marker's
 * `Link`).
 */
export function paintSideMarker(
  ctx: PageCtx,
  marker: NonNullable<VDTLineSegment['sideMarker']>,
  x: number,
  baseline: number,
  textHex: string,
  fontCache: FontCache,
  fallback: PDFFont,
): void {
  paintRuns(ctx, marker.runs, x, baseline, textHex, fontCache, fallback);
}
