// The walk over the SVG tree into the vector items: shapes, text laid
// out in chunks, clips, ids and the viewBox aspect
// (#1276: split out of svgVector.ts).
import { shapedSvgText } from '../../text/shapedText.js';
import { needsComplexShaping, complexShaperReady } from '../../../complexShaping.js';
import { isFontFaceOnlyStyleSheet } from 'postext';
import type { VectorItem, VectorFontResolver, VectorClip, VectorTextRun, PathSeg, VectorPaint, VectorGradient, VectorGradientStop, VectorMask, VectorDrawing } from '../svgVector.js';
import { type Matrix, Unsupported, unsupported, parsePathData, rectSegs, ellipseSegs, pointsSegs, mul, parseTransform, transformSegs, lengthScale } from './geometry.js';
import { type Style, ROOT_STYLE, parseLength, parseNumberOrPercent, parsePaint, cascade, type Paint } from './style.js';
import { type XmlEl, localName } from './xml.js';

// ------------------------------------------------------------ conversion

/** Elements that never render and can be skipped with their subtrees. */
const SKIPPED = new Set(['title', 'desc', 'metadata', 'defs', 'clipPath', 'style', 'linearGradient', 'radialGradient', 'mask']);
/** Structural elements traversed like a group. */
const GROUPS = new Set(['g', 'a']);
/** Basic shapes. */
const SHAPES = new Set(['path', 'rect', 'circle', 'ellipse', 'line', 'polyline', 'polygon']);

export interface Walker {
  byId: Map<string, XmlEl>;
  shapes: VectorItem[];
  depth: number;
  fonts: VectorFontResolver | undefined;
  probe: boolean;
}

/** Attributes that reposition glyphs individually; none are supported. */
const TEXT_UNSUPPORTED_ATTRS = ['rotate', 'textLength', 'lengthAdjust'];

/** Single numeric value of an `x` / `y` / `dx` / `dy` list, or undefined. */
function singleCoord(value: string | undefined): number | undefined {
  if (value === undefined) return undefined;
  const parts = value.trim().split(/[\s,]+/).filter((v) => v !== '');
  if (parts.length === 0) return undefined;
  if (parts.length > 1) unsupported('per-glyph positioning');
  return parseLength(parts[0], 0);
}

/** Collapse whitespace the way `xml:space="default"` does for SVG text. */
function collapseWhitespace(raw: string): string {
  return raw.replace(/[\n\r\t]/g, ' ').replace(/ {2,}/g, ' ');
}

interface TextChunk {
  runs: VectorTextRun[];
  anchor: 'start' | 'middle' | 'end';
  direction: 'ltr' | 'rtl';
  /** Local → root transform of the run that opened the chunk. */
  matrix: Matrix;
}

/** Lay out a `text` element: walks its runs and `tspan`s, positions each run
 *  on the current pen, then applies `text-anchor` per absolutely positioned
 *  chunk. Text in a font the resolver cannot provide bails out. */
function layoutText(w: Walker, el: XmlEl, m: Matrix, style: Style, clips: VectorClip[]): void {
  if (!w.fonts) unsupported('text (no font resolver)');
  const resolver = w.fonts!;
  const chunks: TextChunk[] = [];
  let pen = { x: 0, y: 0 };
  let chunk: TextChunk | null = null;
  let pendingSpace = false;
  let started = false;
  // Each run's advance, as it was laid out.
  const widths = new Map<VectorTextRun, number>();

  const visit = (node: XmlEl, nm: Matrix, ns: Style, isRoot: boolean): void => {
    for (const a of TEXT_UNSUPPORTED_ATTRS) if (node.attrs[a] !== undefined) unsupported(a);
    if (node.attrs['transform'] !== undefined && !isRoot) unsupported('tspan transform');
    const x = singleCoord(node.attrs['x']);
    const y = singleCoord(node.attrs['y']);
    const dx = singleCoord(node.attrs['dx']) ?? 0;
    const dy = singleCoord(node.attrs['dy']) ?? 0;
    if (x !== undefined) pen = { ...pen, x };
    if (y !== undefined) pen = { ...pen, y };
    pen = { x: pen.x + dx, y: pen.y + dy };
    if (isRoot || x !== undefined || y !== undefined) {
      chunk = { runs: [], anchor: ns.textAnchor, direction: ns.direction, matrix: nm };
      chunks.push(chunk);
    }
    for (const c of node.content) {
      if (typeof c === 'string') {
        let text = collapseWhitespace(c);
        if (text === '') continue;
        if (!started) {
          text = text.replace(/^ +/, '');
          if (text === '') continue;
        }
        if (pendingSpace && !text.startsWith(' ')) text = ' ' + text;
        pendingSpace = text.endsWith(' ');
        text = text.replace(/ +$/, '');
        if (text === '') continue;
        started = true;
        const font = resolver(ns.fontFamilies, ns.fontWeight, ns.italic);
        if (!font) unsupported(`font ${ns.fontFamilies.join(', ') || '(default)'}`);
        const fillPaint = ns.fill === 'none' || (typeof ns.fill === 'object' && 'url' in ns.fill) ? null : ns.fill === 'currentColor' ? ns.color : ns.fill;
        if (typeof ns.fill === 'object' && 'url' in ns.fill) unsupported('gradient text');
        const alpha = fillPaint ? fillPaint.alpha * ns.fillOpacity * ns.opacity : 0;
        if (ns.stroke !== 'none') unsupported('stroked text');
        // Right-to-left and joining scripts are shaped by HarfBuzz, and
        // measured by it; without it they go to the raster embed.
        const complex = needsComplexShaping(text);
        if (complex && !complexShaperReady()) unsupported('complex-script text (HarfBuzz not loaded)');
        const shaped = complex && font!.pdfFont ? shapedSvgText(font!.pdfFont, text, ns.fontSize, ns.direction) : null;
        const width = shaped ? shaped.advance : font!.widthOf(text, ns.fontSize);
        if (fillPaint && alpha > 0 && ns.visible) {
          const run: VectorTextRun = {
            text, font: font!, size: ns.fontSize, x: pen.x, y: pen.y, matrix: nm,
            fill: { hex: fillPaint.hex, alpha, ...(fillPaint.ink ? { ink: fillPaint.ink } : {}) },
            ...(complex ? { base: ns.direction } : {}),
          };
          chunk!.runs.push(run);
          widths.set(run, width);
        }
        pen = { x: pen.x + width, y: pen.y };
        continue;
      }
      const { local, foreign } = localName(c.name);
      if (foreign) continue;
      if (local !== 'tspan') unsupported(`text child ${local}`);
      if (c.attrs['display']?.trim() === 'none') continue;
      const cs = cascade(ns, c.attrs);
      visit(c, nm, cs, false);
    }
  };
  visit(el, m, style, true);

  const runs: VectorTextRun[] = [];
  for (const ch of chunks) {
    if (ch.runs.length === 0) continue;
    const first = ch.runs[0]!;
    const last = ch.runs[ch.runs.length - 1]!;
    const width = last.x + (widths.get(last) ?? 0) - first.x;
    // A right-to-left chunk runs leftwards from its start: its `tspan`s
    // take their places from the right, and `start` names its right end.
    const rtl = ch.direction === 'rtl';
    const placed = rtl ? ch.runs.map((r) => ({ ...r, x: first.x + width - (r.x - first.x) - (widths.get(r) ?? 0) })) : ch.runs;
    const anchor = rtl ? (ch.anchor === 'start' ? 'end' : ch.anchor === 'end' ? 'start' : 'middle') : ch.anchor;
    const shift = anchor === 'middle' ? -width / 2 : anchor === 'end' ? -width : 0;
    for (const r of placed) runs.push(shift === 0 ? r : { ...r, x: r.x + shift });
  }
  if (runs.length > 0) w.shapes.push({ kind: 'text', runs, clips });
}

function shapeSegs(el: XmlEl): PathSeg[] {
  const a = el.attrs;
  const len = (name: string, fallback = 0): number => parseLength(a[name], fallback);
  switch (el.name) {
    case 'path': {
      const d = a['d'];
      if (!d || d.trim() === '') return [];
      return parsePathData(d);
    }
    case 'rect': {
      const w = len('width');
      const h = len('height');
      if (w <= 0 || h <= 0) return [];
      let rx = a['rx'] !== undefined && a['rx'] !== 'auto' ? len('rx') : -1;
      let ry = a['ry'] !== undefined && a['ry'] !== 'auto' ? len('ry') : -1;
      if (rx < 0 && ry < 0) rx = ry = 0;
      else if (rx < 0) rx = ry;
      else if (ry < 0) ry = rx;
      return rectSegs(len('x'), len('y'), w, h, rx, ry);
    }
    case 'circle': {
      const r = len('r');
      return r > 0 ? ellipseSegs(len('cx'), len('cy'), r, r) : [];
    }
    case 'ellipse': {
      const rx = a['rx'] === 'auto' ? len('ry') : len('rx');
      const ry = a['ry'] === 'auto' ? len('rx') : len('ry');
      return rx > 0 && ry > 0 ? ellipseSegs(len('cx'), len('cy'), rx, ry) : [];
    }
    case 'line':
      return [['M', len('x1'), len('y1')], ['L', len('x2'), len('y2')]];
    case 'polyline':
      return a['points'] ? pointsSegs(a['points'], false) : [];
    case 'polygon':
      return a['points'] ? pointsSegs(a['points'], true) : [];
    default:
      return unsupported(el.name);
  }
}

function hrefOf(el: XmlEl): string | undefined {
  return el.attrs['href'] ?? el.attrs['xlink:href'];
}

function applyPt(m: Matrix, x: number, y: number): [number, number] {
  return [m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]];
}

function segsBounds(segs: PathSeg[]): [number, number, number, number] {
  let minX = Infinity, minY = Infinity, maxX = -Infinity, maxY = -Infinity;
  const pt = (x: number, y: number) => {
    if (x < minX) minX = x;
    if (y < minY) minY = y;
    if (x > maxX) maxX = x;
    if (y > maxY) maxY = y;
  };
  for (const s of segs) {
    if (s[0] === 'M' || s[0] === 'L') pt(s[1], s[2]);
    else if (s[0] === 'C') {
      pt(s[1], s[2]);
      pt(s[3], s[4]);
      pt(s[5], s[6]);
    }
  }
  if (!Number.isFinite(minX)) return [0, 0, 0, 0];
  return [minX, minY, maxX, maxY];
}

function transformBbox(b: [number, number, number, number], m: Matrix): [number, number, number, number] {
  const pts = [
    applyPt(m, b[0], b[1]),
    applyPt(m, b[2], b[1]),
    applyPt(m, b[2], b[3]),
    applyPt(m, b[0], b[3]),
  ];
  let minX = Infinity, minY = Infinity, maxX = -Infinity, maxY = -Infinity;
  for (const [x, y] of pts) {
    if (x < minX) minX = x;
    if (y < minY) minY = y;
    if (x > maxX) maxX = x;
    if (y > maxY) maxY = y;
  }
  return [minX, minY, maxX, maxY];
}

function parseStopStyle(el: XmlEl): { hex: string; alpha: number } {
  let colorStr = el.attrs['stop-color'];
  let opacityStr = el.attrs['stop-opacity'];
  if (el.attrs['style']) {
    for (const decl of el.attrs['style'].split(';')) {
      const colon = decl.indexOf(':');
      if (colon < 0) continue;
      const k = decl.slice(0, colon).trim().toLowerCase();
      const v = decl.slice(colon + 1).trim().replace(/\s*!important$/i, '');
      if (k === 'stop-color') colorStr = v;
      else if (k === 'stop-opacity') opacityStr = v;
    }
  }
  const p = colorStr ? parsePaint(colorStr) : { hex: '#000000', alpha: 1 };
  if (p === 'none' || p === 'currentColor' || 'url' in p) return { hex: '#000000', alpha: 0 };
  const stopOp = opacityStr !== undefined ? Math.max(0, Math.min(1, parseNumberOrPercent(opacityStr, 1))) : 1;
  return { hex: p.hex, alpha: p.alpha * stopOp };
}

function resolveGradient(
  w: Walker,
  id: string,
  localBbox: [number, number, number, number],
  ctm: Matrix,
  alphaMultiplier: number,
): VectorGradient {
  const chain: XmlEl[] = [];
  const seen = new Set<string>();
  let cur: XmlEl | undefined = w.byId.get(id);
  while (cur && chain.length < 8) {
    const loc = localName(cur.name).local;
    if (loc !== 'linearGradient' && loc !== 'radialGradient') unsupported(`paint server ${loc}`);
    chain.push(cur);
    const h = hrefOf(cur);
    const nextId = h?.startsWith('#') ? h.slice(1) : undefined;
    if (!nextId || seen.has(nextId)) break;
    seen.add(nextId);
    cur = w.byId.get(nextId);
  }
  if (chain.length === 0) unsupported(`gradient #${id}`);
  const first = chain[0]!;
  const kind = localName(first.name).local === 'radialGradient' ? 'radial' : 'linear';
  const attr = (name: string): string | undefined => {
    for (const node of chain) {
      if (node.attrs[name] !== undefined) return node.attrs[name];
    }
    return undefined;
  };
  let stopOwner: XmlEl | undefined;
  for (const node of chain) {
    if (node.children.some((c) => localName(c.name).local === 'stop')) {
      stopOwner = node;
      break;
    }
  }
  const stops: VectorGradientStop[] = [];
  for (const c of stopOwner?.children ?? []) {
    if (localName(c.name).local !== 'stop') continue;
    const offset = Math.max(0, Math.min(1, parseNumberOrPercent(c.attrs['offset'] ?? '0', 0)));
    const { hex, alpha } = parseStopStyle(c);
    stops.push({ offset, hex, alpha });
  }
  if (stops.length === 0) unsupported(`empty gradient #${id}`);
  stops.sort((a, b) => a.offset - b.offset);

  const units = attr('gradientUnits') ?? 'objectBoundingBox';
  const gt = parseTransform(attr('gradientTransform'));
  const [bx0, by0, bx1, by1] = localBbox;
  const bw = Math.max(1e-6, bx1 - bx0);
  const bh = Math.max(1e-6, by1 - by0);
  const spaceM: Matrix = units === 'userSpaceOnUse'
    ? mul(ctm, gt)
    : mul(ctm, mul([bw, 0, 0, bh, bx0, by0], gt));

  const val = (name: string, def: number): number => {
    const raw = attr(name);
    if (raw === undefined) return def;
    return units === 'userSpaceOnUse' ? parseLength(raw, def) : parseNumberOrPercent(raw, def);
  };

  let coords: number[];
  if (kind === 'linear') {
    const x1 = val('x1', 0);
    const y1 = val('y1', 0);
    const x2 = val('x2', units === 'userSpaceOnUse' ? bw : 1);
    const y2 = val('y2', 0);
    const [p0x, p0y] = applyPt(spaceM, x1, y1);
    const [p1x, p1y] = applyPt(spaceM, x2, y2);
    coords = [p0x, p0y, p1x, p1y];
  } else {
    const cx = val('cx', 0.5);
    const cy = val('cy', 0.5);
    const r = val('r', 0.5);
    const fx = val('fx', cx);
    const fy = val('fy', cy);
    const [pcx, pcy] = applyPt(spaceM, cx, cy);
    const [pfx, pfy] = applyPt(spaceM, fx, fy);
    const pr = Math.max(1e-4, r * lengthScale(spaceM));
    coords = [pfx, pfy, 0, pcx, pcy, pr];
  }

  return {
    kind,
    coords,
    stops,
    alpha: alphaMultiplier,
    bbox: transformBbox(localBbox, ctm),
  };
}

function resolveMask(
  w: Walker,
  attrs: Record<string, string>,
  ctm: Matrix,
  localBbox?: [number, number, number, number],
): VectorMask | undefined {
  const raw = attrs['mask'];
  if (raw === undefined) return undefined;
  const v = raw.trim();
  if (v === '' || v === 'none') return undefined;
  const m = /^url\(\s*['"]?#([^'")\s]+)['"]?\s*\)$/.exec(v);
  if (!m) unsupported(`mask ${v}`);
  const target = w.byId.get(m[1]!);
  if (!target || localName(target.name).local !== 'mask') unsupported('mask target');
  const contentUnits = target.attrs['maskContentUnits'] ?? 'userSpaceOnUse';
  let maskM = ctm;
  if (contentUnits === 'objectBoundingBox' && localBbox) {
    const [bx0, by0, bx1, by1] = localBbox;
    maskM = mul(ctm, [Math.max(1e-6, bx1 - bx0), 0, 0, Math.max(1e-6, by1 - by0), bx0, by0]);
  }
  const sub: Walker = { byId: w.byId, shapes: [], depth: w.depth + 1, fonts: w.fonts, probe: w.probe };
  for (const child of target.children) walk(sub, child, maskM, ROOT_STYLE, []);
  if (sub.shapes.length === 0) return undefined;
  let bbox: [number, number, number, number];
  if (localBbox) {
    bbox = transformBbox(localBbox, ctm);
  } else {
    let minX = Infinity, minY = Infinity, maxX = -Infinity, maxY = -Infinity;
    for (const item of sub.shapes) {
      if (item.kind === 'path') {
        const b = segsBounds(item.segs);
        if (b[0] < minX) minX = b[0];
        if (b[1] < minY) minY = b[1];
        if (b[2] > maxX) maxX = b[2];
        if (b[3] > maxY) maxY = b[3];
      }
    }
    bbox = Number.isFinite(minX) ? [minX, minY, maxX, maxY] : [0, 0, 100, 100];
  }
  return { items: sub.shapes, bbox };
}

function resolveClip(w: Walker, attrs: Record<string, string>, ctm: Matrix, style: Style): VectorClip | null {
  const raw = attrs['clip-path'];
  if (raw === undefined) return null;
  const v = raw.trim();
  if (v === 'none' || v === '') return null;
  const m = /^url\(\s*['"]?#([^'")\s]+)['"]?\s*\)$/.exec(v);
  if (!m) return unsupported(`clip-path ${v}`);
  const target = w.byId.get(m[1]!);
  if (!target || target.name !== 'clipPath') return unsupported('clip-path target');
  const units = target.attrs['clipPathUnits'];
  if (units !== undefined && units !== 'userSpaceOnUse') unsupported('clipPathUnits');
  if (target.attrs['clip-path'] !== undefined) unsupported('nested clip-path');
  const clipCtm = mul(ctm, parseTransform(target.attrs['transform']));
  const clipStyle = cascade(style, target.attrs);
  const segs: PathSeg[] = [];
  let evenOdd = clipStyle.clipEvenOdd;
  const visit = (el: XmlEl, m2: Matrix, s: Style, depth: number): void => {
    if (depth > 16) unsupported('clip recursion');
    const { local, foreign } = localName(el.name);
    if (foreign || local === 'title' || local === 'desc' || local === 'metadata') return;
    const s2 = cascade(s, el.attrs);
    if (el.attrs['display']?.trim() === 'none') return;
    const m3 = mul(m2, parseTransform(el.attrs['transform']));
    if (SHAPES.has(local)) {
      evenOdd = s2.clipEvenOdd;
      segs.push(...transformSegs(shapeSegs({ ...el, name: local }), m3));
    } else if (local === 'use') {
      const href = hrefOf(el);
      const id = href?.startsWith('#') ? href.slice(1) : undefined;
      const ref = id ? w.byId.get(id) : undefined;
      if (!ref) unsupported('use target');
      const m4 = mul(m3, [1, 0, 0, 1, parseLength(el.attrs['x'], 0), parseLength(el.attrs['y'], 0)]);
      visit(ref!, m4, s2, depth + 1);
    } else {
      unsupported(`clipPath child ${local}`);
    }
  };
  for (const child of target.children) visit(child, clipCtm, clipStyle, 0);
  return { segs, evenOdd };
}

export function walk(
  w: Walker,
  el: XmlEl,
  ctm: Matrix,
  parentStyle: Style,
  clips: VectorClip[],
  inheritedBlend?: string,
  inheritedMask?: VectorMask,
): void {
  if (w.depth > 64) unsupported('nesting depth');
  const { local, foreign } = localName(el.name);
  if (foreign) return; // inkscape:*, sodipodi:*, rdf:* …
  if (SKIPPED.has(local)) {
    // A sheet of `@font-face` rules only (the faces an author embedded,
    // #630) changes no geometry: its text is set in the embedded fonts.
    if (local === 'style' && el.hasText && !isFontFaceOnlyStyleSheet(el.content.filter((c): c is string => typeof c === 'string').join(''))) {
      unsupported('style sheet');
    }
    return;
  }
  const attrs = el.attrs;
  if (attrs['display']?.trim() === 'none') return;
  if (!w.probe) {
    // Painting-only concerns: a probe still wants the text underneath.
    if (attrs['filter'] !== undefined && attrs['filter'].trim() !== 'none') unsupported('filter');
    if (attrs['marker-start'] || attrs['marker-mid'] || attrs['marker-end']) unsupported('marker');
  }
  const style = cascade(parentStyle, attrs);
  const effectiveBlend = style.blendMode !== 'normal' ? style.blendMode : inheritedBlend;
  const m = mul(ctm, parseTransform(attrs['transform']));
  const clipHere = w.probe ? null : resolveClip(w, attrs, m, style);
  const nextClips = clipHere ? [...clips, clipHere] : clips;

  if (GROUPS.has(local) || (local === 'svg' && w.depth === 0)) {
    const groupMask = w.probe ? undefined : resolveMask(w, attrs, m);
    const activeMask = groupMask ?? inheritedMask;
    w.depth++;
    for (const child of el.children) {
      if (!w.probe) {
        walk(w, child, m, style, nextClips, effectiveBlend, activeMask);
      } else {
        try {
          walk(w, child, m, style, nextClips, effectiveBlend, activeMask);
        } catch (err) {
          if (!(err instanceof Unsupported)) throw err;
        }
      }
    }
    w.depth--;
    return;
  }
  if (local === 'use') {
    const href = hrefOf(el);
    const id = href?.startsWith('#') ? href.slice(1) : undefined;
    const ref = id ? w.byId.get(id) : undefined;
    if (!ref) return unsupported('use target');
    const refLocal = localName(ref.name).local;
    if (refLocal === 'symbol' || refLocal === 'svg') unsupported('use of symbol');
    const m2 = mul(m, [1, 0, 0, 1, parseLength(attrs['x'], 0), parseLength(attrs['y'], 0)]);
    const useMask = w.probe ? undefined : resolveMask(w, attrs, m2);
    w.depth++;
    walk(w, ref, m2, style, nextClips, effectiveBlend, useMask ?? inheritedMask);
    w.depth--;
    return;
  }
  if (SHAPES.has(local)) {
    if (!style.visible) return;
    const segs = shapeSegs({ ...el, name: local });
    if (segs.length === 0) return;
    const localBbox = segsBounds(segs);
    const resolveSolid = (p: Paint): VectorPaint | null => {
      if (p === 'none') return null;
      if (p === 'currentColor') return style.color;
      if ('url' in p) return null;
      return p;
    };
    let fillOut: VectorPaint | VectorGradient | null = null;
    if (typeof style.fill === 'object' && 'url' in style.fill) {
      const gradAlpha = style.fillOpacity * style.opacity;
      if (gradAlpha > 0) fillOut = resolveGradient(w, style.fill.url, localBbox, m, gradAlpha);
    } else {
      const fillPaint = resolveSolid(style.fill);
      const fillAlpha = fillPaint ? fillPaint.alpha * style.fillOpacity * style.opacity : 0;
      if (fillPaint && fillAlpha > 0) {
        fillOut = { hex: fillPaint.hex, alpha: fillAlpha, ...(fillPaint.ink ? { ink: fillPaint.ink } : {}) };
      }
    }
    if (typeof style.stroke === 'object' && 'url' in style.stroke) unsupported('gradient stroke');
    const strokePaint = resolveSolid(style.stroke);
    const strokeAlpha = strokePaint ? strokePaint.alpha * style.strokeOpacity * style.opacity : 0;
    const scale = lengthScale(m);
    const strokeWidth = style.strokeWidth * scale;
    const strokeOut = strokePaint && strokeAlpha > 0 && strokeWidth > 0
      ? {
        hex: strokePaint.hex,
        alpha: strokeAlpha,
        ...(strokePaint.ink ? { ink: strokePaint.ink } : {}),
        width: strokeWidth,
        cap: style.cap,
        join: style.join,
        miterLimit: style.miterLimit,
        dash: style.dash ? style.dash.map((d) => d * scale) : null,
        dashOffset: style.dashOffset * scale,
      }
      : null;
    if (!fillOut && !strokeOut) return;
    const maskHere = w.probe ? undefined : resolveMask(w, attrs, m, localBbox);
    const activeMask = maskHere ?? inheritedMask;
    w.shapes.push({
      kind: 'path',
      segs: transformSegs(segs, m),
      fill: fillOut,
      evenOdd: style.evenOdd,
      stroke: strokeOut,
      clips: nextClips,
      ...(effectiveBlend ? { blendMode: effectiveBlend } : {}),
      ...(activeMask ? { mask: activeMask } : {}),
    });
    return;
  }
  if (local === 'text') {
    const before = w.shapes.length;
    layoutText(w, el, m, style, nextClips);
    const maskHere = w.probe ? undefined : resolveMask(w, attrs, m);
    const activeMask = maskHere ?? inheritedMask;
    for (let i = before; i < w.shapes.length; i++) {
      const item = w.shapes[i]!;
      if (effectiveBlend) item.blendMode = effectiveBlend;
      if (activeMask) item.mask = activeMask;
    }
    return;
  }
  if (local === 'image') {
    // A data-URI PNG / JPEG stretched into its box (`preserveAspectRatio`
    // is not honoured: the box is taken as the picture's extent).
    if (!style.visible) return;
    const href = hrefOf(el) ?? '';
    const dm = /^data:image\/(png|jpeg|jpg);base64,([\s\S]*)$/i.exec(href.trim());
    if (!dm) return unsupported('image source');
    const width = parseLength(attrs['width'], 0);
    const height = parseLength(attrs['height'], 0);
    if (width <= 0 || height <= 0) return;
    if (w.probe) return;
    let data: Uint8Array;
    try {
      const bin = atob(dm[2]!.replace(/\s+/g, ''));
      data = new Uint8Array(bin.length);
      for (let i = 0; i < bin.length; i++) data[i] = bin.charCodeAt(i);
    } catch {
      return unsupported('image data');
    }
    const ix = parseLength(attrs['x'], 0);
    const iy = parseLength(attrs['y'], 0);
    const maskHere = resolveMask(w, attrs, m, [ix, iy, ix + width, iy + height]);
    const activeMask = maskHere ?? inheritedMask;
    w.shapes.push({
      kind: 'image',
      data,
      format: dm[1]!.toLowerCase() === 'png' ? 'png' : 'jpeg',
      x: ix,
      y: iy,
      width,
      height,
      matrix: m,
      clips: nextClips,
      ...(style.opacity < 1 ? { opacity: style.opacity } : {}),
      ...(effectiveBlend ? { blendMode: effectiveBlend } : {}),
      ...(activeMask ? { mask: activeMask } : {}),
    });
    return;
  }
  // tspan outside text, svg (nested), symbol, switch, foreignObject,
  // pattern, filter, marker, …
  unsupported(local);
}

export function indexIds(el: XmlEl, byId: Map<string, XmlEl>): void {
  const id = el.attrs['id'];
  if (id && !byId.has(id)) byId.set(id, el);
  for (const c of el.children) indexIds(c, byId);
}

export function parseAspect(value: string | undefined): VectorDrawing['aspect'] {
  const v = (value ?? 'xMidYMid meet').trim().split(/\s+/);
  if (v[0] === 'none') return null;
  const m = /^x(Min|Mid|Max)Y(Min|Mid|Max)$/.exec(v[0] ?? '');
  if (!m) return unsupported('preserveAspectRatio');
  const pos = (s: string): 0 | 0.5 | 1 => (s === 'Min' ? 0 : s === 'Mid' ? 0.5 : 1);
  return { xAlign: pos(m[1]!), yAlign: pos(m[2]!), slice: v[1] === 'slice' };
}
