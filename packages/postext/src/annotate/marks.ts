/**
 * Annotation marks (#1763): highlights, underlines, struck words,
 * replacements written between the lines, insertion carets, notes flagged
 * in the margin and boxes, laid out over a laid-out document's pages.
 *
 * The layout works in each piece's own frame ({@link TextRect.quad}: the
 * line's run, top to foot), so a strike crosses the letters and a
 * replacement stands over them on a horizontal, a right-to-left and a
 * vertical page alike, and in a turned frame. It returns drawing
 * primitives on the sheet (page px), which {@link paintAnnotations} and
 * {@link annotationsSvg} paint and {@link annotationAt} hit-tests.
 *
 * A mark knows nothing of who made it or what became of it: the host
 * picks the kind, the colour and the label from its own records.
 */
import type { BoundingBox, VDTDocument, VDTPage } from '../vdt.js';
import { flowRectToPage } from '../vdt.js';
import { caretRect, rangeRects, type TextGeometryOptions, type TextRange, type TextRect } from '../geometry/rangeGeometry.js';
import type { FramePoint } from '../geometry/frameSpace.js';
import { documentShapingLanguage, measureInLanguage } from '../geometry/measureLanguage.js';

/** The kinds of mark. */
export type AnnotationKind = 'highlight' | 'underline' | 'strike' | 'replace' | 'insert' | 'note' | 'box';

export const ANNOTATION_KINDS: readonly AnnotationKind[] = ['highlight', 'underline', 'strike', 'replace', 'insert', 'note', 'box'];

/** A mark on a range of a chapter's Markdown. */
export interface Annotation {
  /** The host's id: {@link annotationAt} answers with it. */
  id: string;
  kind: AnnotationKind;
  /** The range marked; an `insert` marks the point `range.start`. */
  range: TextRange;
  /** `replace`: the new text; `insert`: the text inserted. */
  text?: string;
  /** `note`: a short label in its flag (a number, an initial). */
  label?: string;
  /** A CSS colour; each kind has a default ({@link DEFAULT_ANNOTATION_COLORS}). */
  color?: string;
  /** The chapter the range is in (`TextGeometryOptions.chapter`). */
  chapter?: number;
}

/** Defaults: each at least 3:1 against white paper and against dark paper
 *  (#1e1e1e), so a mark reads on both. */
export const DEFAULT_ANNOTATION_COLORS: Readonly<Record<AnnotationKind, string>> = {
  highlight: '#c08300',
  underline: '#2f6fd6',
  strike: '#d6322b',
  replace: '#d6322b',
  insert: '#1f8a4c',
  note: '#8a55d6',
  box: '#2f6fd6',
};

/** A drawing primitive on the sheet, page px. */
export type MarkPrimitive =
  | { type: 'polygon'; points: FramePoint[]; fill?: string; stroke?: string; lineWidth?: number; opacity?: number; dash?: number[] }
  | { type: 'line'; from: FramePoint; to: FramePoint; stroke: string; lineWidth: number; dash?: number[]; opacity?: number }
  | { type: 'text'; at: FramePoint; text: string; font: string; fill: string; angle: number; align: 'left' | 'center' | 'right' };

/** One mark laid out on one page. */
export interface AnnotationShape {
  id: string;
  kind: AnnotationKind;
  pageIndex: number;
  color: string;
  /** Painted in order. */
  primitives: MarkPrimitive[];
  /** Where a press finds the mark: polygons on the sheet. */
  hitAreas: FramePoint[][];
  /** The bounds of the whole mark on the sheet. */
  bounds: BoundingBox;
}

export interface AnnotationLayoutOptions extends Pick<TextGeometryOptions, 'ownChapter' | 'pages'> {
  /** The family the marks' own text is set in. Default `system-ui, sans-serif`. */
  fontFamily?: string;
  /** How the marks' text is measured: by default the browser's canvas, in
   *  the document's language, else an estimate. */
  measure?: (text: string, font: string) => number | null;
  /** Which margin a note's flag goes to: the nearer one (default), or the
   *  `start` or `end` margin of the line (left and right on a
   *  left-to-right page, head and foot on a vertical one). */
  noteSide?: 'nearest' | 'start' | 'end';
  /** Opacity of a highlight. Default 0.35. */
  highlightOpacity?: number;
  /** The colour of the paper behind the labels of replacements and
   *  insertions. Default white. */
  paper?: string;
}

type Vec = FramePoint;
const add = (a: Vec, b: Vec): Vec => ({ x: a.x + b.x, y: a.y + b.y });
const sub = (a: Vec, b: Vec): Vec => ({ x: a.x - b.x, y: a.y - b.y });
const mul = (a: Vec, k: number): Vec => ({ x: a.x * k, y: a.y * k });
const len = (a: Vec): number => Math.hypot(a.x, a.y);
const unit = (a: Vec): Vec => { const l = len(a) || 1; return { x: a.x / l, y: a.y / l }; };

/** A piece's own frame: `along` the line, `down` across it to its foot,
 *  its run and its height in px. */
function frameOf(r: TextRect) {
  const along = sub(r.quad[1], r.quad[0]);
  const down = sub(r.quad[3], r.quad[0]);
  return { along: unit(along), down: unit(down), run: len(along), height: len(down) };
}

function boundsOf(points: Vec[]): BoundingBox {
  const xs = points.map((p) => p.x);
  const ys = points.map((p) => p.y);
  const x = Math.min(...xs);
  const y = Math.min(...ys);
  return { x, y, width: Math.max(...xs) - x, height: Math.max(...ys) - y };
}

/** The polygon of a line `from`→`to` grown by `half` px on each side. */
function lineArea(from: Vec, to: Vec, half: number): Vec[] {
  const n = unit({ x: -(to.y - from.y), y: to.x - from.x });
  return [add(from, mul(n, -half)), add(to, mul(n, -half)), add(to, mul(n, half)), add(from, mul(n, half))];
}

function measureWith(options: AnnotationLayoutOptions | undefined, lang: string | undefined) {
  return (text: string, font: string, size: number): number => {
    const m = options?.measure ? options.measure(text, font) : measureInLanguage(lang, text, font);
    return m ?? [...text].length * size * 0.55;
  };
}

/** The text area of a page on the sheet. */
function textArea(page: VDTPage): BoundingBox {
  const area = (page as { contentArea?: BoundingBox }).contentArea;
  return area ? flowRectToPage(page, area) : { x: 0, y: 0, width: page.width, height: page.height };
}

/** A text set over a line, kept to push it clear of its neighbours. */
interface OverText {
  shape: AnnotationShape;
  prim: Extract<MarkPrimitive, { type: 'text' }>;
  prims: Array<Extract<MarkPrimitive, { type: 'text' }>>;
  backdrop: Extract<MarkPrimitive, { type: 'polygon' }>;
  em: number;
  area: Vec[];
  along: Vec;
  width: number;
}

interface Ctx {
  /** The colour behind text the marks set (labels). */
  paper: string;
  overTexts: OverText[];
  doc: VDTDocument;
  options: AnnotationLayoutOptions | undefined;
  family: string;
  measure: (text: string, font: string, size: number) => number;
}

const mid = (a: Vec, b: Vec): Vec => ({ x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 });
const isVertical = (f: { along: Vec }) => Math.abs(f.along.y) > Math.abs(f.along.x);

function strikeLine(r: TextRect, color: string): { prim: MarkPrimitive; area: Vec[] } {
  const f = frameOf(r);
  const w = Math.max(1, f.height * 0.07);
  // Through the letters: on a horizontal line at the middle of the
  // lowercase letters, from the text's em (the line's height grows with
  // the leading); down the middle of a vertical column, whose glyphs stand
  // centred in it.
  const up = mul(f.down, -r.fontSize * 0.27);
  const from = isVertical(f) ? mid(r.quad[0], r.quad[3]) : add(r.baseline[0], up);
  const to = isVertical(f) ? mid(r.quad[1], r.quad[2]) : add(r.baseline[1], up);
  return { prim: { type: 'line', from, to, stroke: color, lineWidth: w }, area: lineArea(from, to, Math.max(3, w)) };
}

function underLine(r: TextRect, color: string): { prim: MarkPrimitive; area: Vec[] } {
  const f = frameOf(r);
  const w = Math.max(1, f.height * 0.06);
  if (isVertical(f)) {
    // A sideline on the right of the column, as Chinese and Japanese set
    // it: halfway between the glyphs' edge and the line box's.
    const inset = mul(f.down, Math.max(0, (f.height - r.fontSize) / 4));
    const from = add(r.quad[0], inset);
    const to = add(r.quad[1], inset);
    return { prim: { type: 'line', from, to, stroke: color, lineWidth: w }, area: lineArea(from, to, Math.max(3, w)) };
  }
  const shift = mul(f.down, r.fontSize * 0.13);
  const from = add(r.baseline[0], shift);
  const to = add(r.baseline[1], shift);
  return { prim: { type: 'line', from, to, stroke: color, lineWidth: w }, area: lineArea(from, to, Math.max(3, w)) };
}

/** Text set over a piece of a line, centred on `centreAlong` along it and
 *  turned with it: on a paper-coloured label with a thin rule in the mark's
 *  colour, its foot just over the letters of the line (the leading is
 *  rarely room enough for it, so it may cover the foot of the line above,
 *  which the label keeps readable). */
function overText(ctx: Ctx, r: TextRect, centreAlong: number, text: string, color: string) {
  const f = frameOf(r);
  const em = r.fontSize;
  const size = Math.max(4, em * 0.62);
  const font = `${size}px ${ctx.family}`;
  // The letters' top is about 0.72 em over the baseline: the label stands
  // over them, on the line's "top" side (the right of a vertical column).
  const top = add(add(r.baseline[0], mul(f.along, centreAlong)), mul(f.down, -em * 0.74));
  if (isVertical(f)) {
    // Set upright, one character under another, down the column.
    const chars = [...text];
    const run = chars.length * size;
    const mid = add(top, mul(f.down, -size * 0.62));
    const start = add(mid, mul(f.along, -run / 2));
    const half = size * 0.62;
    const label = [
      add(add(start, mul(f.along, -size * 0.2)), mul(f.down, half)),
      add(add(start, mul(f.along, run + size * 0.2)), mul(f.down, half)),
      add(add(start, mul(f.along, run + size * 0.2)), mul(f.down, -half)),
      add(add(start, mul(f.along, -size * 0.2)), mul(f.down, -half)),
    ];
    const backdrop: Extract<MarkPrimitive, { type: 'polygon' }> = { type: 'polygon', points: label, fill: ctx.paper, stroke: color, lineWidth: Math.max(0.5, em * 0.04), opacity: 0.94 };
    const prims: Array<Extract<MarkPrimitive, { type: 'text' }>> = chars.map((ch, k) => ({
      type: 'text', at: add(add(start, mul(f.along, (k + 0.85) * size)), mul(f.down, 0)), text: ch, font, fill: color, angle: 0, align: 'center',
    }));
    return { backdrop, prims, prim: prims[0]!, area: label, width: run + size * 0.4, along: f.along, down: f.down, em };
  }
  const width = ctx.measure(text, font, size);
  // Read left to right: a mirrored line's frame runs the other way.
  const reads = f.along.x * f.down.y - f.along.y * f.down.x < 0 ? mul(f.along, -1) : f.along;
  const angle = Math.atan2(reads.y, reads.x);
  const at = add(top, mul(f.down, -size * 0.32));
  const half = width / 2 + size * 0.3;
  const label = [
    add(add(at, mul(f.along, -half)), mul(f.down, size * 0.28)),
    add(add(at, mul(f.along, half)), mul(f.down, size * 0.28)),
    add(add(at, mul(f.along, half)), mul(f.down, -size * 0.98)),
    add(add(at, mul(f.along, -half)), mul(f.down, -size * 0.98)),
  ];
  const backdrop: Extract<MarkPrimitive, { type: 'polygon' }> = { type: 'polygon', points: label, fill: ctx.paper, stroke: color, lineWidth: Math.max(0.5, em * 0.04), opacity: 0.94 };
  const prim: Extract<MarkPrimitive, { type: 'text' }> = { type: 'text', at, text, font, fill: color, angle, align: 'center' };
  return { backdrop, prims: [prim], prim, area: label, width: half * 2, along: f.along, down: f.down, em };
}

function shapeOf(a: Annotation, pageIndex: number, color: string, primitives: MarkPrimitive[], hitAreas: Vec[][]): AnnotationShape {
  const pts = hitAreas.flat();
  return { id: a.id, kind: a.kind, pageIndex, color, primitives, hitAreas, bounds: pts.length ? boundsOf(pts) : { x: 0, y: 0, width: 0, height: 0 } };
}

/** The pieces of a range grouped by page. */
function byPage(pieces: TextRect[]): Map<number, TextRect[]> {
  const out = new Map<number, TextRect[]>();
  for (const p of pieces) {
    const list = out.get(p.pageIndex) ?? [];
    list.push(p);
    out.set(p.pageIndex, list);
  }
  return out;
}

function geometryOptions(a: Annotation, options: AnnotationLayoutOptions | undefined): TextGeometryOptions {
  return { ...(a.chapter !== undefined ? { chapter: a.chapter } : {}), ...(options?.ownChapter !== undefined ? { ownChapter: options.ownChapter } : {}), ...(options?.pages ? { pages: options.pages } : {}) };
}

/** A note waiting for its place in the margin. */
interface PendingFlag {
  a: Annotation;
  pageIndex: number;
  color: string;
  anchor: Vec;
  piece: TextRect;
  shapeIndex: number;
}

function layoutOne(ctx: Ctx, a: Annotation, flags: PendingFlag[], out: AnnotationShape[]): void {
  const color = a.color ?? DEFAULT_ANNOTATION_COLORS[a.kind];
  const gopts = geometryOptions(a, ctx.options);
  if (a.kind === 'insert') {
    const caret = caretRect(ctx.doc, a.range.start, gopts);
    if (!caret) return;
    const foot = caret.to;
    const top = caret.from;
    const down = unit(sub(foot, top));
    // Along the line: a quarter turn from its foot, against the clock.
    const along = { x: down.y, y: -down.x };
    const h = len(sub(foot, top));
    const block = ctx.doc.blocks.find((b) => b.id === caret.blockId);
    const m = block?.fontString ? /([\d.]+)px/.exec(block.fontString) : null;
    const em = m ? Number(m[1]) : h * 0.7;
    const s = Math.max(2, em * 0.42);
    // A caret mark at the foot of the line, its point at the insertion.
    const wedge = [add(foot, mul(down, -s * 0.15)), add(add(foot, mul(along, s * 0.55)), mul(down, s * 0.85)), add(add(foot, mul(along, -s * 0.55)), mul(down, s * 0.85))];
    const prims: MarkPrimitive[] = [{ type: 'polygon', points: wedge, fill: color }];
    const areas: Vec[][] = [wedge];
    if (a.text) {
      // The baseline is about a fifth of the line's height over its foot.
      const base = add(foot, mul(down, -h * 0.22));
      const rect: TextRect = { pageIndex: caret.pageIndex, blockId: caret.blockId, rect: boundsOf([top, foot]), quad: [top, add(top, along), add(foot, along), foot], baseline: [base, add(base, along)], fontSize: em };
      const t = overText(ctx, rect, 0, a.text, color);
      prims.push(t.backdrop, ...t.prims);
      areas.push(t.area);
      out.push(shapeOf(a, caret.pageIndex, color, prims, areas));
      ctx.overTexts.push({ shape: out[out.length - 1]!, prims: t.prims, prim: t.prim, backdrop: t.backdrop, em: t.em, area: t.area, along: t.along, width: t.width });
      return;
    }
    out.push(shapeOf(a, caret.pageIndex, color, prims, areas));
    return;
  }
  const pieces = rangeRects(ctx.doc, a.range, gopts);
  for (const [pageIndex, list] of byPage(pieces)) {
    const prims: MarkPrimitive[] = [];
    const areas: Vec[][] = [];
    for (const r of list) {
      if (a.kind === 'highlight' || a.kind === 'note') {
        prims.push({ type: 'polygon', points: r.quad, fill: color, opacity: a.kind === 'note' ? 0.18 : ctx.options?.highlightOpacity ?? 0.35 });
        areas.push(r.quad);
      } else if (a.kind === 'box') {
        const f = frameOf(r);
        const pad = Math.max(1, f.height * 0.06);
        const q = [
          add(add(r.quad[0], mul(f.along, -pad)), mul(f.down, -pad)),
          add(add(r.quad[1], mul(f.along, pad)), mul(f.down, -pad)),
          add(add(r.quad[2], mul(f.along, pad)), mul(f.down, pad)),
          add(add(r.quad[3], mul(f.along, -pad)), mul(f.down, pad)),
        ];
        prims.push({ type: 'polygon', points: q, stroke: color, lineWidth: Math.max(1, f.height * 0.06) });
        areas.push(q);
      } else if (a.kind === 'underline') {
        const u = underLine(r, color);
        prims.push(u.prim);
        areas.push(u.area, r.quad);
      } else {
        const s = strikeLine(r, color);
        prims.push(s.prim);
        areas.push(s.area, r.quad);
      }
    }
    let over: ReturnType<typeof overText> | undefined;
    if (a.kind === 'replace' && a.text && list.length > 0 && pageIndex === pieces[0]!.pageIndex) {
      const first = list[0]!;
      over = overText(ctx, first, frameOf(first).run / 2, a.text, color);
      prims.push(over.backdrop, ...over.prims);
      areas.push(over.area);
    }
    out.push(shapeOf(a, pageIndex, color, prims, areas));
    if (over) ctx.overTexts.push({ shape: out[out.length - 1]!, prims: over.prims, prim: over.prim, backdrop: over.backdrop, em: over.em, area: over.area, along: over.along, width: over.width });
    if (a.kind === 'note' && pageIndex === pieces[0]!.pageIndex) {
      flags.push({ a, pageIndex, color, anchor: list[0]!.quad[0], piece: list[0]!, shapeIndex: out.length - 1 });
    }
  }
}

/** Texts set over the same line, pushed apart along it (later ones
 *  forward) so that none covers another. */
function separateOverTexts(texts: OverText[]): void {
  const overlaps = (p: Vec[], q: Vec[]): boolean => {
    const a = boundsOf(p);
    const b = boundsOf(q);
    return a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height;
  };
  const dot = (v: Vec, w: Vec) => v.x * w.x + v.y * w.y;
  const byPageIndex = new Map<number, OverText[]>();
  for (const t of texts) {
    const list = byPageIndex.get(t.shape.pageIndex) ?? [];
    list.push(t);
    byPageIndex.set(t.shape.pageIndex, list);
  }
  for (const list of byPageIndex.values()) {
    list.sort((p, q) => dot(p.prim.at, p.along) - dot(q.prim.at, q.along));
    for (let i = 1; i < list.length; i++) {
      const t = list[i]!;
      for (let j = 0; j < i; j++) {
        const o = list[j]!;
        if (!overlaps(t.area, o.area)) continue;
        // Forward along the line by the overlap and a gap.
        const shift = (dot(o.prim.at, t.along) + o.width / 2) - (dot(t.prim.at, t.along) - t.width / 2) + t.em * 0.3;
        if (shift <= 0) continue;
        const d = mul(t.along, shift);
        for (const q of t.prims) q.at = add(q.at, d);
        for (let k = 0; k < t.area.length; k++) t.area[k] = add(t.area[k]!, d);
        if (t.backdrop.points !== t.area) t.backdrop.points = t.backdrop.points.map((p) => add(p, d));
        t.shape.bounds = boundsOf(t.shape.hitAreas.flat());
      }
    }
  }
}

/** Notes' flags, stacked in the margins of each page so that none covers
 *  another, each with a leader to the start of its range. */
/** `label`, or as much of it as fits in `room` px with an ellipsis; the
 *  note's number when not even a letter does. */
function fitLabel(ctx: Ctx, label: string, font: string, size: number, room: number, fallback: string): string {
  if (ctx.measure(label, font, size) <= room) return label;
  const chars = [...label];
  for (let n = chars.length - 1; n >= 1; n--) {
    const cut = `${chars.slice(0, n).join('').trimEnd()}…`;
    if (ctx.measure(cut, font, size) <= room) return cut;
  }
  return fallback;
}

function placeFlags(ctx: Ctx, flags: PendingFlag[], out: AnnotationShape[]): void {
  const groups = new Map<string, PendingFlag[]>();
  for (const f of flags) {
    const page = ctx.doc.pages[f.pageIndex];
    if (!page) continue;
    const area = textArea(page);
    const frame = frameOf(f.piece);
    const horizontalLines = Math.abs(frame.along.x) >= Math.abs(frame.along.y);
    let side: 'low' | 'high';
    const centre = { x: area.x + area.width / 2, y: area.y + area.height / 2 };
    const pref = ctx.options?.noteSide ?? 'nearest';
    if (pref === 'nearest') side = horizontalLines ? (f.anchor.x < centre.x ? 'low' : 'high') : (f.anchor.y < centre.y ? 'low' : 'high');
    else {
      // `start` is where the line starts: left, or right on a mirrored
      // line; the head on a vertical page.
      const startLow = horizontalLines ? frame.along.x > 0 : frame.along.y > 0;
      side = (pref === 'start') === startLow ? 'low' : 'high';
    }
    const key = `${f.pageIndex}:${horizontalLines ? 'h' : 'v'}:${side}`;
    const list = groups.get(key) ?? [];
    list.push(f);
    groups.set(key, list);
  }
  for (const [key, list] of groups) {
    const [pageStr, dir, side] = key.split(':');
    const page = ctx.doc.pages[Number(pageStr)]!;
    const area = textArea(page);
    const horizontal = dir === 'h';
    // Sized from the text the notes mark.
    const size = Math.max(4, Math.max(...list.map((f) => f.piece.fontSize)) * 0.78);
    const font = `600 ${size}px ${ctx.family}`;
    // Across a side margin a flag keeps within it: a longer label is cut
    // short (the whole one stays the host's, on the annotation).
    const across = horizontal ? (side === 'low' ? area.x : page.width - (area.x + area.width)) - size * 0.4 : Infinity;
    const items = list.map((f, i) => {
      const label = fitLabel(ctx, f.a.label ?? String(i + 1), font, size, Math.max(size * 1.6, across) - size, String(i + 1));
      const w = Math.max(size * 1.6, ctx.measure(label, font, size) + size);
      const h = size * 1.6;
      return { f, label, w, h };
    });
    // Along the margin: by the anchors' place, then pushed apart.
    const pos = (v: Vec) => (horizontal ? v.y : v.x);
    items.sort((p, q) => pos(p.f.anchor) - pos(q.f.anchor));
    const lo = size * 0.5;
    const hi = (horizontal ? page.height : page.width) - size * 0.5;
    const gap = size * 0.35;
    const starts: number[] = [];
    let next = lo;
    for (const it of items) {
      const span = horizontal ? it.h : it.w;
      const want = pos(it.f.anchor) - span / 2;
      const s = Math.max(next, want);
      starts.push(s);
      next = s + span + gap;
    }
    // Pushed past the foot: back up from it.
    let limit = hi;
    for (let i = items.length - 1; i >= 0; i--) {
      const span = horizontal ? items[i]!.h : items[i]!.w;
      if (starts[i]! + span > limit) starts[i] = Math.max(lo, limit - span);
      limit = starts[i]! - gap;
    }
    items.forEach((it, i) => {
      // Across the margin: centred in it, or at the page's edge when the
      // margin is narrower than the flag.
      let x: number;
      let y: number;
      if (horizontal) {
        const room = side === 'low' ? area.x : page.width - (area.x + area.width);
        const centreX = side === 'low' ? room / 2 : area.x + area.width + room / 2;
        x = Math.max(2, Math.min(page.width - it.w - 2, centreX - it.w / 2));
        y = starts[i]!;
      } else {
        const room = side === 'low' ? area.y : page.height - (area.y + area.height);
        const centreY = side === 'low' ? room / 2 : area.y + area.height + room / 2;
        y = Math.max(2, Math.min(page.height - it.h - 2, centreY - it.h / 2));
        x = starts[i]!;
      }
      const box = [{ x, y }, { x: x + it.w, y }, { x: x + it.w, y: y + it.h }, { x, y: y + it.h }];
      const attach = horizontal
        ? { x: side === 'low' ? x + it.w : x, y: y + it.h / 2 }
        : { x: x + it.w / 2, y: side === 'low' ? y + it.h : y };
      const shape = out[it.f.shapeIndex]!;
      shape.primitives.push(
        { type: 'line', from: attach, to: it.f.anchor, stroke: it.f.color, lineWidth: Math.max(0.5, size * 0.08), dash: [size * 0.25, size * 0.25] },
        { type: 'polygon', points: box, fill: it.f.color },
        { type: 'text', at: { x: x + it.w / 2, y: y + it.h / 2 + size * 0.35 }, text: it.label, font, fill: '#ffffff', angle: 0, align: 'center' },
      );
      shape.hitAreas.push(box);
      shape.bounds = boundsOf(shape.hitAreas.flat());
    });
  }
}

/**
 * Lay `annotations` out on the pages of `doc`: one shape per mark and
 * page (a range over two pages gives two), in the order given, so a mark
 * given later is painted over one given earlier. A mark whose range is
 * not on the pages gives no shape.
 */
export function layoutAnnotations(doc: VDTDocument, annotations: readonly Annotation[], options?: AnnotationLayoutOptions): AnnotationShape[] {
  const ctx: Ctx = {
    paper: options?.paper ?? '#ffffff',
    overTexts: [],
    doc,
    options,
    family: options?.fontFamily ?? 'system-ui, sans-serif',
    measure: measureWith(options, documentShapingLanguage(doc)),
  };
  const out: AnnotationShape[] = [];
  const flags: PendingFlag[] = [];
  for (const a of annotations) layoutOne(ctx, a, flags, out);
  separateOverTexts(ctx.overTexts);
  placeFlags(ctx, flags, out);
  return out;
}
