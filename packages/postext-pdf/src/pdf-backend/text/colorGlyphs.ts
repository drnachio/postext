// Colour fonts in the PDF (#2015): a glyph of a COLRv0 / COLRv1 font, or
// of an SVG-in-OpenType one, painted as PDF vectors where the text shows
// it. The text itself is still written, invisible (`3 Tr`), so it reads,
// searches and tags as text; its glyphs are then drawn after it with the
// drawing operations HarfBuzz's paint API gives (`harfbuzzPaint.ts`) or
// the SVG table's documents (`svgGlyphs.ts`): clips to outlines, solid
// fills, linear and radial gradients as PDF shadings, sweep gradients as
// thin wedges. Composite modes other than "over" are painted as over.
import {
  type Color,
  type PDFFont,
  type PDFOperator,
  PDFArray,
  PDFDict,
  PDFHexString,
  PDFName,
  PDFNumber,
  type PDFRef,
  appendBezierCurve,
  clip,
  clipEvenOdd,
  closePath,
  concatTransformationMatrix,
  endPath,
  fill,
  lineTo,
  moveTo,
  popGraphicsState,
  pushGraphicsState,
  rectangle,
  setFillingColor,
  PDFOperator as Operator,
} from 'pdf-lib';
import { glyphPainter, type GlyphPathCommand, type PaintOp, type PaintStop, type PaintExtend, type HbFontHandle } from 'postext/shaping';
import { loadedHarfBuzz } from '../../complexShaping.js';
import { alphaOf, alphaStateOp, colorFromHex, opt } from '../primitives/color.js';
import type { PageCtx } from '../primitives.js';
import { SvgGlyphTable, tableOffset, type PaintOpColor } from './svgGlyphs.js';
import type { TextShow } from '../primitives/textShows.js';

/** What a colour font is drawn from. */
interface ColorFace {
  colr: boolean;
  svg?: SvgGlyphTable;
  bytes: Uint8Array;
  upem: number;
  /** The font file's glyph id of a CID of the embedded font. */
  gid(cid: number): number;
  /** The `W` width of a CID, thousandths of the font size. */
  width(cid: number): number;
  hb?: HbFontHandle;
  ops: Map<string, PaintOp[] | null>;
}

interface Embedder {
  font: { unitsPerEm: number; getGlyph(id: number): { advanceWidth: number } };
  fontData: Uint8Array;
  glyphs?: Array<{ id: number; advanceWidth: number } | undefined>;
  subset?: unknown;
}

const faces = new WeakMap<PDFFont, ColorFace | null>();
/** The colour font file of an embedded font, which pdf-lib was handed
 *  without its colour tables (`withoutColorTables`). */
const colorFiles = new WeakMap<PDFFont, Uint8Array>();

/** Note that `font` was embedded from the colour font `bytes`. */
export function noteColorFont(font: PDFFont, bytes: Uint8Array): void {
  colorFiles.set(font, bytes);
}

/** The colour tables a font may hold. fontkit reads a `COLR` glyph as
 *  layers it cannot subset, so the embedded file goes without them; the
 *  glyphs keep their ids and outlines. */
const COLOR_TABLES = new Set(['COLR', 'CPAL', 'SVG ', 'CBDT', 'CBLC', 'sbix']);

/** `bytes` without its colour tables, or `bytes` when it holds none. */
export function withoutColorTables(bytes: Uint8Array): Uint8Array {
  if (bytes.byteLength < 12) return bytes;
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const count = view.getUint16(4);
  const kept: Array<{ tag: string; record: number; offset: number; length: number }> = [];
  for (let i = 0; i < count; i++) {
    const record = 12 + i * 16;
    if (record + 16 > bytes.byteLength) return bytes;
    const tag = String.fromCharCode(bytes[record]!, bytes[record + 1]!, bytes[record + 2]!, bytes[record + 3]!);
    if (!COLOR_TABLES.has(tag)) kept.push({ tag, record, offset: view.getUint32(record + 8), length: view.getUint32(record + 12) });
  }
  if (kept.length === count) return bytes;
  const head = 12 + kept.length * 16;
  let size = head;
  for (const t of kept) size += (t.length + 3) & ~3;
  const out = new Uint8Array(size);
  const w = new DataView(out.buffer);
  out.set(bytes.subarray(0, 4), 0);
  w.setUint16(4, kept.length);
  let pow = 1;
  let log = 0;
  while (pow * 2 <= kept.length) {
    pow *= 2;
    log++;
  }
  w.setUint16(6, pow * 16);
  w.setUint16(8, log);
  w.setUint16(10, kept.length * 16 - pow * 16);
  let at = head;
  kept.forEach((t, i) => {
    out.set(bytes.subarray(t.record, t.record + 8), 12 + i * 16);
    w.setUint32(12 + i * 16 + 8, at);
    w.setUint32(12 + i * 16 + 12, t.length);
    out.set(bytes.subarray(t.offset, t.offset + t.length), at);
    at += (t.length + 3) & ~3;
  });
  return out;
}

/** Whether a font file holds colour glyphs this writer paints: a `COLR`
 *  table, or an `SVG ` one. */
export function isColorFontFile(bytes: Uint8Array): boolean {
  return tableOffset(bytes, 'COLR') !== undefined || tableOffset(bytes, 'SVG ') !== undefined;
}

function colorFace(font: PDFFont): ColorFace | null {
  let face = faces.get(font);
  if (face !== undefined) return face;
  face = null;
  const embedder = (font as unknown as { embedder?: Embedder }).embedder;
  const bytes = colorFiles.get(font);
  if (embedder && bytes) {
    const colr = tableOffset(bytes, 'COLR') !== undefined;
    const svg = colr ? undefined : SvgGlyphTable.of(bytes);
    if (colr || svg) {
      const upem = embedder.font.unitsPerEm;
      const subset = !!embedder.subset;
      const glyphOf = (cid: number) => (subset ? embedder.glyphs?.[cid - 1] : embedder.font.getGlyph(cid));
      face = {
        colr,
        ...(svg ? { svg } : {}),
        bytes,
        upem,
        gid: (cid) => (subset ? embedder.glyphs?.[cid - 1]?.id ?? 0 : cid),
        width: (cid) => (cid === 0 && subset ? 1000 : ((glyphOf(cid)?.advanceWidth ?? 0) * 1000) / upem),
        ops: new Map(),
      };
    }
  }
  faces.set(font, face);
  return face;
}

/** Whether any show of a text object is set in a colour font, and
 *  HarfBuzz (for COLR) is there to paint it. */
export function colorShows(shows: readonly TextShow[]): boolean {
  for (const show of shows) {
    const face = colorFace(show.font);
    if (face && (!face.colr || loadedHarfBuzz())) return true;
  }
  return false;
}

/** Whether `font` is a colour font whose glyphs are painted as vectors. */
export function paintsColorGlyphs(font: PDFFont): boolean {
  const face = colorFace(font);
  return !!face && (!face.colr || !!loadedHarfBuzz());
}

/** A glyph to paint: its face, CID and pen position (thousandths of the
 *  font size from the text object's origin). */
interface PlacedGlyph {
  face: ColorFace;
  cid: number;
  pen: number;
}

function placedGlyphs(shows: readonly TextShow[], trackingPerMille: number): PlacedGlyph[] {
  const out: PlacedGlyph[] = [];
  let pen = 0;
  for (const show of shows) {
    const { name, args } = show.op as unknown as { name: string; args: unknown[] };
    if (name !== 'Tj' && name !== 'TJ') continue;
    const face = paintsColorGlyphs(show.font) ? colorFace(show.font) : null;
    const embedder = (show.font as unknown as { embedder?: Embedder }).embedder;
    const width = face ? face.width : (cid: number) => widthOf(embedder, cid);
    const run = (hex: string) => {
      for (let i = 0; i + 4 <= hex.length; i += 4) {
        const cid = parseInt(hex.slice(i, i + 4), 16);
        if (face && cid !== 0) out.push({ face, cid, pen });
        pen += width(cid) + trackingPerMille;
      }
    };
    const arg = args[0];
    if (arg instanceof PDFHexString) run(arg.asString());
    else if (arg instanceof PDFArray) {
      for (const part of arg.asArray()) {
        if (part instanceof PDFHexString) run(part.asString());
        else if (part instanceof PDFNumber) pen -= part.asNumber();
      }
    }
  }
  return out;
}

function widthOf(embedder: Embedder | undefined, cid: number): number {
  if (!embedder) return 0;
  const glyph = embedder.subset ? embedder.glyphs?.[cid - 1] : embedder.font.getGlyph(cid);
  if (!glyph) return embedder.subset && cid === 0 ? 1000 : 0;
  return (glyph.advanceWidth * 1000) / embedder.font.unitsPerEm;
}

/** The PDF colour channels of a pdf-lib colour. */
function channelsOf(color: Color): { space: string; c: number[] } {
  const c = color as unknown as Record<string, number> & { type: string };
  if (c.type === 'CMYK') return { space: 'DeviceCMYK', c: [c.cyan!, c.magenta!, c.yellow!, c.key!] };
  if (c.type === 'Grayscale') return { space: 'DeviceGray', c: [c.gray!] };
  if (c.type === 'RGB') return { space: 'DeviceRGB', c: [c.red!, c.green!, c.blue!] };
  return { space: 'DeviceRGB', c: [0, 0, 0] };
}

const hex2 = (n: number) => Math.max(0, Math.min(255, Math.round(n))).toString(16).padStart(2, '0');

/** Paint the colour glyphs of a text object whose text matrix puts its
 *  origin at `(x, y)` points, mirrored when `mirror`. */
export function paintColorGlyphs(
  ctx: PageCtx,
  shows: readonly TextShow[],
  origin: { x: number; y: number; mirror: boolean },
  sizePt: number,
  textColor: Color,
  trackingPt: number,
): PDFOperator[] {
  const glyphs = placedGlyphs(shows, sizePt > 0 ? (trackingPt * 1000) / sizePt : 0);
  if (glyphs.length === 0) return [];
  const ops: PDFOperator[] = [];
  const fgChannels = channelsOf(textColor);
  const fg = foregroundOf(textColor);
  const fgKey = `${fg.r},${fg.g},${fg.b},${fg.a}`;
  const painter = new OpWriter(ctx, ops, textColor, alphaOf(textColor), fgChannels);
  for (const glyph of glyphs) {
    const { face } = glyph;
    const gid = face.gid(glyph.cid);
    const key = `${gid}|${fgKey}`;
    let paint = face.ops.get(key);
    if (paint === undefined) {
      paint = readGlyph(face, gid, fg) ?? null;
      face.ops.set(key, paint);
    }
    if (!paint || paint.length === 0) continue;
    const s = sizePt / face.upem;
    const a = origin.mirror ? -1 : 1;
    ops.push(pushGraphicsState(), concatTransformationMatrix(a * s, 0, 0, s, origin.x + a * (glyph.pen / 1000) * sizePt, origin.y));
    painter.write(paint);
    ops.push(popGraphicsState());
  }
  return ops;
}

function foregroundOf(color: Color): PaintOpColor {
  const { space, c } = channelsOf(color);
  const a = Math.round(alphaOf(color) * 255);
  if (space === 'DeviceGray') return { r: c[0]! * 255, g: c[0]! * 255, b: c[0]! * 255, a };
  if (space === 'DeviceCMYK') {
    const k = 1 - c[3]!;
    return { r: (1 - c[0]!) * k * 255, g: (1 - c[1]!) * k * 255, b: (1 - c[2]!) * k * 255, a };
  }
  return { r: c[0]! * 255, g: c[1]! * 255, b: c[2]! * 255, a };
}

function readGlyph(face: ColorFace, gid: number, fg: PaintOpColor): PaintOp[] | undefined {
  if (face.colr) {
    const hb = loadedHarfBuzz();
    if (!hb) return undefined;
    face.hb ??= hb.openFont(face.bytes, face);
    const fgColor = ((Math.round(fg.r) << 24) | (Math.round(fg.g) << 16) | (Math.round(fg.b) << 8) | Math.round(fg.a)) >>> 0;
    return glyphPainter(hb).paint(face.hb, gid, 0, fgColor);
  }
  return face.svg?.paint(gid, fg);
}

const shadingRefs = new WeakMap<object, Map<string, PDFRef>>();
const shadingNames = new WeakMap<object, Map<PDFRef, string>>();

/** Far enough to cover a glyph under any transform a font sets. */
const FAR = 1 << 15;

class OpWriter {
  constructor(
    private readonly ctx: PageCtx,
    private readonly out: PDFOperator[],
    private readonly textColor: Color,
    private readonly textAlpha: number,
    private readonly fgChannels: { space: string; c: number[] },
  ) {}

  write(paint: readonly PaintOp[]): void {
    const out = this.out;
    for (const op of paint) {
      switch (op.op) {
        case 'pushTransform': {
          const [xx, yx, xy, yy, dx, dy] = op.m;
          out.push(pushGraphicsState(), concatTransformationMatrix(xx, yx, xy, yy, dx, dy));
          break;
        }
        case 'pushClipPath':
          out.push(pushGraphicsState(), ...pathOps(op.path), op.evenOdd ? clipEvenOdd() : clip(), endPath());
          break;
        case 'pushClipRect': {
          const [x0, y0, x1, y1] = op.rect;
          out.push(pushGraphicsState(), rectangle(x0, y0, x1 - x0, y1 - y0), clip(), endPath());
          break;
        }
        case 'popTransform':
        case 'popClip':
          out.push(popGraphicsState());
          break;
        case 'solid':
          this.solid(op.color, () => [rectangle(-FAR, -FAR, 2 * FAR, 2 * FAR), fill()]);
          break;
        case 'linear':
          this.linear(op.stops, op.extend, op.points);
          break;
        case 'radial':
          this.radial(op.stops, op.extend, op.circles);
          break;
        case 'sweep':
          this.sweep(op.stops, op.extend, op.center, op.angles);
          break;
        default:
          break;
      }
    }
  }

  /** The pdf-lib colour of a paint colour, and its alpha. */
  private color(c: PaintOpColor & { foreground?: boolean }): { color: Color; alpha: number } {
    if ((c as { foreground?: boolean }).foreground) return { color: this.textColor, alpha: this.textAlpha * (c.a / 255) };
    const color = colorFromHex(`#${hex2(c.r)}${hex2(c.g)}${hex2(c.b)}${hex2(c.a)}`, this.ctx.colorSpace);
    return { color, alpha: alphaOf(color) };
  }

  private solid(c: PaintOpColor, shape: () => PDFOperator[]): void {
    const { color, alpha } = this.color(c);
    if (alpha <= 0) return;
    this.out.push(pushGraphicsState(), ...opt(alphaStateOp(this.ctx, alpha)), setFillingColor(color), ...shape(), popGraphicsState());
  }

  private channels(stop: PaintStop): { space: string; c: number[]; alpha: number } {
    if (stop.color.foreground) return { ...this.fgChannels, alpha: this.textAlpha * (stop.color.a / 255) };
    const { color, alpha } = this.color(stop.color);
    return { ...channelsOf(color), alpha };
  }

  /** A shading function over `stops` (offsets 0…1), repeated or
   *  reflected over `periods` when the gradient goes on that way. */
  private shadingFunction(stops: readonly PaintStop[], space: string, periods: readonly number[], extend: PaintExtend): { fn: PDFDict; alpha: number } {
    const doc = this.ctx.page.doc.context;
    const unrolled: Array<{ t: number; c: number[] }> = [];
    let alpha = 0;
    const seen = stops.map((s) => this.channels(s));
    for (const ch of seen) alpha += ch.alpha;
    alpha /= Math.max(1, seen.length);
    const sameSpace = (c: { space: string; c: number[] }) => (c.space === space ? c.c : space === 'DeviceGray' ? [c.c[0] ?? 0] : c.c);
    for (const k of periods) {
      const flip = extend === 'reflect' && Math.abs(k) % 2 === 1;
      const order = flip ? [...stops.keys()].reverse() : [...stops.keys()];
      for (const i of order) {
        const t = flip ? k + 1 - stops[i]!.offset : k + stops[i]!.offset;
        unrolled.push({ t, c: sameSpace(seen[i]!) });
      }
    }
    const t0 = unrolled[0]!.t;
    const t1 = unrolled[unrolled.length - 1]!.t;
    const span = t1 - t0 || 1;
    const functions: PDFDict[] = [];
    const bounds: number[] = [];
    const encode: number[] = [];
    for (let i = 0; i + 1 < unrolled.length; i++) {
      const a = unrolled[i]!;
      const b = unrolled[i + 1]!;
      if (b.t <= a.t && i + 2 < unrolled.length) continue;
      if (functions.length > 0) bounds.push((a.t - t0) / span);
      functions.push(doc.obj({ FunctionType: 2, Domain: [0, 1], C0: a.c, C1: b.c, N: 1 }));
      encode.push(0, 1);
    }
    if (functions.length === 0) {
      const only = unrolled[0]!.c;
      functions.push(doc.obj({ FunctionType: 2, Domain: [0, 1], C0: only, C1: only, N: 1 }));
      encode.push(0, 1);
    }
    const fn = functions.length === 1 ? functions[0]! : doc.obj({ FunctionType: 3, Domain: [0, 1], Functions: functions, Bounds: bounds, Encode: encode });
    return { fn, alpha };
  }

  private shade(dict: Record<string, unknown>, alpha: number): void {
    const ctx = this.ctx;
    const context = ctx.page.doc.context;
    // One shading object per distinct gradient in the file, one name per
    // page: an emoji set a hundred times writes its gradients once.
    let byKey = shadingRefs.get(context);
    if (!byKey) shadingRefs.set(context, (byKey = new Map()));
    const key = JSON.stringify(dict, (_k, v: unknown) => (v instanceof PDFDict ? v.toString() : v));
    let ref = byKey.get(key);
    if (!ref) byKey.set(key, (ref = context.register(context.obj(dict as never))));
    let names = shadingNames.get(ctx.page);
    if (!names) shadingNames.set(ctx.page, (names = new Map()));
    let name = names.get(ref);
    if (!name) {
      const resources = ctx.page.node.normalizedEntries().Resources;
      let shadings = resources.lookupMaybe(PDFName.of('Shading'), PDFDict);
      if (!shadings) {
        shadings = context.obj({});
        resources.set(PDFName.of('Shading'), shadings);
      }
      let n = shadings.keys().length;
      do name = `ShC${++n}`;
      while (shadings.has(PDFName.of(name)));
      shadings.set(PDFName.of(name), ref);
      names.set(ref, name);
    }
    this.out.push(pushGraphicsState(), ...opt(alphaStateOp(ctx, alpha)), Operator.of('sh' as never, [PDFName.of(name)]), popGraphicsState());
  }

  private spaceOf(stops: readonly PaintStop[]): string {
    return this.channels(stops[0]!).space;
  }

  private linear(stops: readonly PaintStop[], extend: PaintExtend, [x0, y0, x1, y1, x2, y2]: readonly number[]): void {
    if (stops.length === 0) return;
    // The axis HarfBuzz's three points give, as hb-cairo reduces them:
    // p1 moved along p0→p2's normal onto the line through p0.
    const q1x = x1! - x0!;
    const q1y = y1! - y0!;
    const q2x = x2! - x0!;
    const q2y = y2! - y0!;
    const s = q2x * q2x + q2y * q2y;
    let ex = x1!;
    let ey = y1!;
    if (s > 1e-6) {
      const k = (q2x * q1x + q2y * q1y) / s;
      ex = x1! - k * q2x;
      ey = y1! - k * q2y;
    }
    const { stops: norm, from, to } = normalized(stops);
    const at = (t: number): [number, number] => [x0! + (ex - x0!) * t, y0! + (ey - y0!) * t];
    const periods = extend === 'pad' ? [0] : range(-8, 8);
    const space = this.spaceOf(norm);
    const { fn, alpha } = this.shadingFunction(norm, space, periods, extend);
    const lo = from + (to - from) * periods[0]!;
    const hi = from + (to - from) * (periods[periods.length - 1]! + 1);
    const [ax, ay] = at(lo);
    const [bx, by] = at(hi);
    this.shade({ ShadingType: 2, ColorSpace: space, Coords: [ax, ay, bx, by], Function: fn, Extend: [true, true] }, alpha);
  }

  private radial(stops: readonly PaintStop[], extend: PaintExtend, [x0, y0, r0, x1, y1, r1]: readonly number[]): void {
    if (stops.length === 0) return;
    const { stops: norm, from, to } = normalized(stops);
    const at = (t: number): [number, number, number] => [x0! + (x1! - x0!) * t, y0! + (y1! - y0!) * t, Math.max(0, r0! + (r1! - r0!) * t)];
    const periods = extend === 'pad' ? [0] : range(0, 16);
    const space = this.spaceOf(norm);
    const { fn, alpha } = this.shadingFunction(norm, space, periods, extend);
    const a = at(from + (to - from) * periods[0]!);
    const b = at(from + (to - from) * (periods[periods.length - 1]! + 1));
    this.shade({ ShadingType: 3, ColorSpace: space, Coords: [...a, ...b], Function: fn, Extend: [true, true] }, alpha);
  }

  /** A sweep gradient as wedges of one degree about its centre. */
  private sweep(stops: readonly PaintStop[], extend: PaintExtend, [cx, cy]: readonly number[], [start, end]: readonly number[]): void {
    if (stops.length === 0) return;
    const span = end! - start! || 1e-6;
    const step = Math.PI / 180;
    for (let a = 0; a < 2 * Math.PI - 1e-9; a += step) {
      let t = (a + step / 2 - start!) / span;
      if (extend === 'repeat') t -= Math.floor(t);
      else if (extend === 'reflect') {
        const k = Math.floor(t);
        t = k % 2 === 0 ? t - k : 1 - (t - k);
      }
      const color = colorAt(stops, t);
      const r = FAR;
      const p0x = cx! + r * Math.cos(a - 0.001);
      const p0y = cy! + r * Math.sin(a - 0.001);
      const p1x = cx! + r * Math.cos(a + step + 0.001);
      const p1y = cy! + r * Math.sin(a + step + 0.001);
      this.solid(color, () => [moveTo(cx!, cy!), lineTo(p0x, p0y), lineTo(p1x, p1y), closePath(), fill()]);
    }
  }
}

function range(from: number, to: number): number[] {
  const out: number[] = [];
  for (let k = from; k <= to; k++) out.push(k);
  return out;
}

/** Stops whose offsets run 0…1, and the offsets they ran over. */
function normalized(stops: readonly PaintStop[]): { stops: PaintStop[]; from: number; to: number } {
  const sorted = [...stops].sort((a, b) => a.offset - b.offset);
  const from = sorted[0]!.offset;
  const to = sorted[sorted.length - 1]!.offset;
  if (to - from < 1e-9) return { stops: [{ ...sorted[0]!, offset: 0 }, { ...sorted[sorted.length - 1]!, offset: 1 }], from, to: from + 1 };
  return { stops: sorted.map((s) => ({ ...s, offset: (s.offset - from) / (to - from) })), from, to };
}

/** The colour of a colour line at `t`, the ends held. */
function colorAt(stops: readonly PaintStop[], t: number): PaintStop['color'] {
  const sorted = [...stops].sort((a, b) => a.offset - b.offset);
  if (t <= sorted[0]!.offset) return sorted[0]!.color;
  for (let i = 0; i + 1 < sorted.length; i++) {
    const a = sorted[i]!;
    const b = sorted[i + 1]!;
    if (t <= b.offset) {
      const f = b.offset - a.offset > 0 ? (t - a.offset) / (b.offset - a.offset) : 0;
      const mix = (u: number, v: number) => u + (v - u) * f;
      return { r: mix(a.color.r, b.color.r), g: mix(a.color.g, b.color.g), b: mix(a.color.b, b.color.b), a: mix(a.color.a, b.color.a), ...(a.color.foreground ? { foreground: true } : {}) };
    }
  }
  return sorted[sorted.length - 1]!.color;
}

/** A glyph path as PDF path operators, quadratics raised to cubics. */
function pathOps(path: readonly GlyphPathCommand[]): PDFOperator[] {
  const out: PDFOperator[] = [];
  let x = 0;
  let y = 0;
  for (const cmd of path) {
    switch (cmd[0]) {
      case 'M':
        out.push(moveTo(cmd[1], cmd[2]));
        [x, y] = [cmd[1], cmd[2]];
        break;
      case 'L':
        out.push(lineTo(cmd[1], cmd[2]));
        [x, y] = [cmd[1], cmd[2]];
        break;
      case 'Q': {
        const [, qx, qy, ex, ey] = cmd;
        out.push(appendBezierCurve(x + (2 / 3) * (qx - x), y + (2 / 3) * (qy - y), ex + (2 / 3) * (qx - ex), ey + (2 / 3) * (qy - ey), ex, ey));
        [x, y] = [ex, ey];
        break;
      }
      case 'C':
        out.push(appendBezierCurve(cmd[1], cmd[2], cmd[3], cmd[4], cmd[5], cmd[6]));
        [x, y] = [cmd[5], cmd[6]];
        break;
      case 'Z':
        out.push(closePath());
        break;
    }
  }
  return out;
}
