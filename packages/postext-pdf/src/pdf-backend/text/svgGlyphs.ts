// SVG-in-OpenType glyphs (#2015): the `SVG ` table's documents read into
// the drawing operations HarfBuzz gives a COLR glyph (`PaintOp`), so one
// writer (`colorGlyphs.ts`) paints both as PDF vectors. A glyph's
// document holds an element `id="glyph{gid}"` drawn in font units, y
// down; paths filled with a colour or a linear or radial gradient,
// `<use>` references, groups with transforms and opacity are read.
// Strokes, masks, filters and text are left out, and a document that is
// gzipped is skipped (the glyph then prints as its outline, if any).
import type { GlyphPathCommand, PaintOp, PaintStop, PaintExtend } from 'postext/shaping';
import { parseXml, localName, type XmlEl } from '../vector/svgVector/xml.js';
import { parsePathData, parseTransform, mul, IDENTITY, type Matrix, ellipseSegs, rectSegs } from '../vector/svgVector/geometry.js';
import { parsePaint } from '../vector/svgVector/style.js';
import type { PathSeg } from '../vector/svgVector.js';

interface SvgDocument {
  root: XmlEl;
  byId: Map<string, XmlEl>;
}

/** The `SVG ` table of a font file: each glyph's document, parsed when
 *  first asked for. */
export class SvgGlyphTable {
  private readonly entries: Array<{ start: number; end: number; offset: number; length: number }> = [];
  private readonly docs = new Map<number, SvgDocument | null>();
  private readonly bytes: Uint8Array;
  private readonly list: number;

  private constructor(bytes: Uint8Array, table: number) {
    this.bytes = bytes;
    const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    this.list = table + view.getUint32(table + 2);
    const count = view.getUint16(this.list);
    for (let i = 0; i < count; i++) {
      const at = this.list + 2 + i * 12;
      if (at + 12 > bytes.byteLength) break;
      this.entries.push({ start: view.getUint16(at), end: view.getUint16(at + 2), offset: view.getUint32(at + 4), length: view.getUint32(at + 8) });
    }
  }

  /** The font's `SVG ` table, or undefined when it has none. */
  static of(bytes: Uint8Array): SvgGlyphTable | undefined {
    const at = tableOffset(bytes, 'SVG ');
    return at === undefined ? undefined : new SvgGlyphTable(bytes, at);
  }

  /** Whether glyph `gid` has a document. */
  has(gid: number): boolean {
    return this.entries.some((e) => gid >= e.start && gid <= e.end);
  }

  /** The drawing operations of glyph `gid`, font units, y up; undefined
   *  when it has no document this reader can draw. */
  paint(gid: number, foreground: PaintOpColor): PaintOp[] | undefined {
    const index = this.entries.findIndex((e) => gid >= e.start && gid <= e.end);
    if (index < 0) return undefined;
    const doc = this.document(index);
    const el = doc?.byId.get(`glyph${gid}`) ?? (doc && this.entries[index]!.start === this.entries[index]!.end ? doc.root : undefined);
    if (!doc || !el) return undefined;
    const ops: PaintOp[] = [{ op: 'pushTransform', m: [1, 0, 0, -1, 0, 0] }];
    try {
      drawElement(doc, el, ops, foreground, 1, 0);
    } catch {
      return undefined;
    }
    ops.push({ op: 'popTransform' });
    return ops;
  }

  private document(index: number): SvgDocument | null {
    let doc = this.docs.get(index);
    if (doc !== undefined) return doc;
    const entry = this.entries[index]!;
    const from = this.list + entry.offset;
    const data = this.bytes.subarray(from, from + entry.length);
    doc = null;
    // A gzipped document (1F 8B) is not read here.
    if (data.length > 2 && !(data[0] === 0x1f && data[1] === 0x8b)) {
      const root = parseXml(new TextDecoder().decode(data));
      if (root) {
        const byId = new Map<string, XmlEl>();
        indexIds(root, byId);
        doc = { root, byId };
      }
    }
    this.docs.set(index, doc);
    return doc;
  }
}

/** The text colour, 0–255 a channel. */
export type PaintOpColor = { r: number; g: number; b: number; a: number };

/** Where table `tag` starts in an sfnt, or undefined. */
export function tableOffset(bytes: Uint8Array, tag: string): number | undefined {
  if (bytes.byteLength < 12) return undefined;
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const count = view.getUint16(4);
  for (let i = 0; i < count; i++) {
    const record = 12 + i * 16;
    if (record + 16 > bytes.byteLength) return undefined;
    if (String.fromCharCode(bytes[record]!, bytes[record + 1]!, bytes[record + 2]!, bytes[record + 3]!) === tag) return view.getUint32(record + 8);
  }
  return undefined;
}

function indexIds(el: XmlEl, byId: Map<string, XmlEl>): void {
  const id = el.attrs['id'];
  if (id !== undefined && !byId.has(id)) byId.set(id, el);
  for (const child of el.children) indexIds(child, byId);
}

/** An element's attribute or its `style` declaration of the same name. */
function prop(el: XmlEl, name: string): string | undefined {
  const style = el.attrs['style'];
  if (style) {
    for (const decl of style.split(';')) {
      const colon = decl.indexOf(':');
      if (colon > 0 && decl.slice(0, colon).trim() === name) return decl.slice(colon + 1).trim();
    }
  }
  return el.attrs[name];
}

function number(value: string | undefined, fallback: number): number {
  if (value === undefined) return fallback;
  const v = value.trim();
  const n = v.endsWith('%') ? Number(v.slice(0, -1)) / 100 : Number(v);
  return Number.isFinite(n) ? n : fallback;
}

function href(el: XmlEl): string | undefined {
  const ref = el.attrs['xlink:href'] ?? el.attrs['href'];
  return ref?.startsWith('#') ? ref.slice(1) : undefined;
}

interface Fill {
  paint: string;
  opacity: number;
  evenOdd: boolean;
}

const MAX_DEPTH = 24;

function drawElement(doc: SvgDocument, el: XmlEl, ops: PaintOp[], fg: PaintOpColor, opacity: number, depth: number, inherited?: Fill): void {
  if (depth > MAX_DEPTH) return;
  const { local, foreign } = localName(el.name);
  if (foreign || local === 'defs' || local === 'linearGradient' || local === 'radialGradient' || local === 'clipPath' || local === 'mask') return;
  if (prop(el, 'display') === 'none' || prop(el, 'visibility') === 'hidden') return;
  const fill: Fill = {
    paint: prop(el, 'fill') ?? inherited?.paint ?? '#000000',
    opacity: number(prop(el, 'fill-opacity'), inherited?.opacity ?? 1),
    evenOdd: (prop(el, 'fill-rule') ?? (inherited?.evenOdd ? 'evenodd' : 'nonzero')) === 'evenodd',
  };
  const own = opacity * number(prop(el, 'opacity'), 1);
  let m: Matrix = parseTransform(el.attrs['transform']);
  if (local === 'use') {
    const x = number(el.attrs['x'], 0);
    const y = number(el.attrs['y'], 0);
    if (x !== 0 || y !== 0) m = mul(m, [1, 0, 0, 1, x, y]);
  }
  const moved = m.some((v, i) => v !== IDENTITY[i]);
  if (moved) ops.push({ op: 'pushTransform', m: svgToPaint(m) });
  if (local === 'use') {
    const id = href(el);
    const target = id ? doc.byId.get(id) : undefined;
    if (target) drawElement(doc, target, ops, fg, own, depth + 1, fill);
  } else if (local === 'g' || local === 'svg' || local === 'symbol' || local === '#root') {
    for (const child of el.children) drawElement(doc, child, ops, fg, own, depth + 1, fill);
  } else {
    const segs = shapeSegs(local, el);
    if (segs && segs.length > 0) drawFill(doc, segs, fill, own, ops, fg);
  }
  if (moved) ops.push({ op: 'popTransform' });
}

/** An SVG matrix `[a b c d e f]` as HarfBuzz's `xx yx xy yy dx dy`. */
function svgToPaint(m: Matrix): [number, number, number, number, number, number] {
  return [m[0], m[1], m[2], m[3], m[4], m[5]];
}

function shapeSegs(local: string, el: XmlEl): PathSeg[] | undefined {
  const a = el.attrs;
  switch (local) {
    case 'path':
      return a['d'] ? parsePathData(a['d']) : undefined;
    case 'rect':
      return rectSegs(number(a['x'], 0), number(a['y'], 0), number(a['width'], 0), number(a['height'], 0), number(a['rx'] ?? a['ry'], 0), number(a['ry'] ?? a['rx'], 0));
    case 'circle':
      return ellipseSegs(number(a['cx'], 0), number(a['cy'], 0), number(a['r'], 0), number(a['r'], 0));
    case 'ellipse':
      return ellipseSegs(number(a['cx'], 0), number(a['cy'], 0), number(a['rx'], 0), number(a['ry'], 0));
    default:
      return undefined;
  }
}

function pathOf(segs: readonly PathSeg[]): GlyphPathCommand[] {
  return segs.map((s) => (s[0] === 'Z' ? (['Z'] as const) : s[0] === 'C' ? (['C', s[1], s[2], s[3], s[4], s[5], s[6]] as const) : ([s[0], s[1], s[2]] as const)));
}

function colorOf(value: string, alpha: number, fg: PaintOpColor): PaintOpColor | undefined {
  if (value.trim().toLowerCase() === 'currentcolor') return { ...fg, a: fg.a * alpha };
  try {
    const paint = parsePaint(value);
    if (paint === 'none' || (typeof paint === 'object' && 'url' in paint)) return undefined;
    if (paint === 'currentColor') return { ...fg, a: fg.a * alpha };
    const h = paint.hex;
    return { r: parseInt(h.slice(1, 3), 16), g: parseInt(h.slice(3, 5), 16), b: parseInt(h.slice(5, 7), 16), a: Math.round(255 * paint.alpha * alpha) };
  } catch {
    return undefined;
  }
}

function drawFill(doc: SvgDocument, segs: readonly PathSeg[], fill: Fill, opacity: number, ops: PaintOp[], fg: PaintOpColor): void {
  const alpha = fill.opacity * opacity;
  const paint = fill.paint.trim();
  if (paint === 'none') return;
  const url = paint.startsWith('url(') ? paint.slice(4, paint.indexOf(')')).trim().replace(/^#/, '') : undefined;
  if (url === undefined) {
    const color = colorOf(paint, alpha, fg);
    if (!color) return;
    ops.push({ op: 'pushClipPath', path: pathOf(segs), ...(fill.evenOdd ? { evenOdd: true } : {}) }, { op: 'solid', color }, { op: 'popClip' });
    return;
  }
  const gradient = doc.byId.get(url);
  if (!gradient) return;
  const kind = localName(gradient.name).local;
  const chain = gradientChain(doc, gradient);
  const attr = (name: string): string | undefined => chain.find((g) => g.attrs[name] !== undefined)?.attrs[name];
  const stops = gradientStops(chain, alpha, fg);
  if (stops.length === 0) return;
  ops.push({ op: 'pushClipPath', path: pathOf(segs), ...(fill.evenOdd ? { evenOdd: true } : {}) });
  let m: Matrix = parseTransform(attr('gradientTransform'));
  const box = attr('gradientUnits') !== 'userSpaceOnUse';
  if (box) {
    const [x0, y0, x1, y1] = bounds(segs);
    m = mul([x1 - x0 || 1, 0, 0, y1 - y0 || 1, x0, y0], m);
  }
  const moved = m.some((v, i) => v !== IDENTITY[i]);
  if (moved) ops.push({ op: 'pushTransform', m: svgToPaint(m) });
  const extend: PaintExtend = attr('spreadMethod') === 'reflect' ? 'reflect' : attr('spreadMethod') === 'repeat' ? 'repeat' : 'pad';
  const len = (name: string, fallback: number) => number(attr(name), fallback);
  if (kind === 'linearGradient') {
    const x1 = len('x1', 0);
    const y1 = len('y1', 0);
    const x2 = len('x2', box ? 1 : 0);
    const y2 = len('y2', 0);
    ops.push({ op: 'linear', stops, extend, points: [x1, y1, x2, y2, x1 - (y2 - y1), y1 + (x2 - x1)] });
  } else if (kind === 'radialGradient') {
    const cx = len('cx', box ? 0.5 : 0);
    const cy = len('cy', box ? 0.5 : 0);
    const r = len('r', box ? 0.5 : 0);
    ops.push({ op: 'radial', stops, extend, circles: [len('fx', cx), len('fy', cy), len('fr', 0), cx, cy, r] });
  }
  if (moved) ops.push({ op: 'popTransform' });
  ops.push({ op: 'popClip' });
}

/** A gradient and the ones it takes its stops and attributes from. */
function gradientChain(doc: SvgDocument, gradient: XmlEl): XmlEl[] {
  const chain = [gradient];
  let at = gradient;
  while (chain.length < 8) {
    const id = href(at);
    const next = id ? doc.byId.get(id) : undefined;
    if (!next || chain.includes(next)) break;
    chain.push(next);
    at = next;
  }
  return chain;
}

function gradientStops(chain: readonly XmlEl[], alpha: number, fg: PaintOpColor): PaintStop[] {
  const owner = chain.find((g) => g.children.some((c) => localName(c.name).local === 'stop'));
  if (!owner) return [];
  const stops: PaintStop[] = [];
  let last = 0;
  for (const child of owner.children) {
    if (localName(child.name).local !== 'stop') continue;
    const offset = Math.max(last, Math.min(1, number(child.attrs['offset'], 0)));
    last = offset;
    const color = colorOf(prop(child, 'stop-color') ?? '#000000', alpha * number(prop(child, 'stop-opacity'), 1), fg);
    if (color) stops.push({ offset, color });
  }
  return stops;
}

function bounds(segs: readonly PathSeg[]): [number, number, number, number] {
  let x0 = Infinity;
  let y0 = Infinity;
  let x1 = -Infinity;
  let y1 = -Infinity;
  for (const s of segs) {
    for (let i = 1; i + 1 < s.length; i += 2) {
      const x = s[i] as number;
      const y = s[i + 1] as number;
      if (x < x0) x0 = x;
      if (x > x1) x1 = x;
      if (y < y0) y0 = y;
      if (y > y1) y1 = y;
    }
  }
  return Number.isFinite(x0) ? [x0, y0, x1, y1] : [0, 0, 1, 1];
}
