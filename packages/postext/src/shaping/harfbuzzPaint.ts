// Colour glyphs read with HarfBuzz's paint API (#2015): a COLRv1 or COLRv0
// glyph, an SVG-in-OpenType glyph or a bitmap one (CBDT, sbix), as the
// list of drawing operations HarfBuzz calls back with, in font units with
// y up: transforms, clips to glyph outlines and rectangles, solid fills,
// linear, radial and sweep gradients, groups and images. postext-pdf
// writes them as PDF vectors (`colorGlyphs.ts`), so an emoji prints as the
// font draws it, at any size, with no bitmap.
//
// HarfBuzz calls functions through its table of function pointers. A
// JavaScript function enters that table wrapped in a WebAssembly function
// of its own type: a module of a few bytes that imports the function and
// exports it again, made once per callback, as Emscripten's `addFunction`
// does.

import type { HarfBuzz, HbFontHandle } from './harfbuzz.js';

/** A path command in font units: move, line, quadratic, cubic, close. */
export type GlyphPathCommand =
  | readonly ['M', number, number]
  | readonly ['L', number, number]
  | readonly ['Q', number, number, number, number]
  | readonly ['C', number, number, number, number, number, number]
  | readonly ['Z'];

/** A colour as HarfBuzz gives it, 0–255 a channel; `foreground` is the
 *  text's colour, at `a` of its own alpha. */
export interface PaintColor {
  r: number;
  g: number;
  b: number;
  a: number;
  foreground?: boolean;
}

/** A stop of a colour line. */
export interface PaintStop {
  offset: number;
  color: PaintColor;
}

/** How a gradient goes on past its stops (`hb_paint_extend_t`). */
export type PaintExtend = 'pad' | 'repeat' | 'reflect';

/** One drawing operation of a colour glyph. */
export type PaintOp =
  | { op: 'pushTransform'; m: readonly [number, number, number, number, number, number] }
  | { op: 'popTransform' }
  | { op: 'pushClipPath'; path: readonly GlyphPathCommand[]; evenOdd?: boolean }
  | { op: 'pushClipRect'; rect: readonly [number, number, number, number] }
  | { op: 'popClip' }
  | { op: 'solid'; color: PaintColor }
  | { op: 'linear'; stops: readonly PaintStop[]; extend: PaintExtend; points: readonly [number, number, number, number, number, number] }
  | { op: 'radial'; stops: readonly PaintStop[]; extend: PaintExtend; circles: readonly [number, number, number, number, number, number] }
  | { op: 'sweep'; stops: readonly PaintStop[]; extend: PaintExtend; center: readonly [number, number]; angles: readonly [number, number] }
  | { op: 'pushGroup' }
  | { op: 'popGroup'; mode: number }
  | { op: 'image'; format: 'png' | 'svg' | 'bgra'; data: Uint8Array; width: number; height: number; glyph: number };

type Sig = { params: string; result: '' | 'i' };

interface PaintExports {
  memory: WebAssembly.Memory;
  __indirect_function_table: WebAssembly.Table;
  malloc(size: number): number;
  free(ptr: number): void;
  hb_paint_funcs_create(): number;
  hb_draw_funcs_create(): number;
  hb_font_paint_glyph(font: number, glyph: number, funcs: number, data: number, palette: number, foreground: number): void;
  hb_font_draw_glyph(font: number, glyph: number, funcs: number, data: number): void;
  hb_color_line_get_color_stops(line: number, start: number, count: number, stops: number): number;
  hb_color_line_get_extend(line: number): number;
  hb_blob_get_length(blob: number): number;
  hb_blob_get_data(blob: number, length: number): number;
  [name: string]: unknown;
}

const I32 = 0x7f;
const F32 = 0x7d;

function leb(n: number): number[] {
  const out: number[] = [];
  do {
    let byte = n & 0x7f;
    n >>>= 7;
    if (n !== 0) byte |= 0x80;
    out.push(byte);
  } while (n !== 0);
  return out;
}

function section(id: number, body: number[]): number[] {
  return [id, ...leb(body.length), ...body];
}

/** A WebAssembly function of type `sig` (`i` an i32, `f` an f32) that
 *  calls `fn`. */
function wasmFunction(fn: (...args: number[]) => number | void, sig: Sig): WebAssembly.ExportValue {
  const params = [...sig.params].map((c) => (c === 'f' ? F32 : I32));
  const results = sig.result === 'i' ? [I32] : [];
  const name = (s: string) => [s.length, ...[...s].map((c) => c.charCodeAt(0))];
  const bytes = new Uint8Array([
    0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00,
    ...section(1, [1, 0x60, ...leb(params.length), ...params, ...leb(results.length), ...results]),
    ...section(2, [1, ...name('e'), ...name('f'), 0x00, 0]),
    ...section(7, [1, ...name('f'), 0x00, 0]),
  ]);
  const instance = new WebAssembly.Instance(new WebAssembly.Module(bytes), { e: { f: fn } });
  return instance.exports.f!;
}

const EXTENDS: readonly PaintExtend[] = ['pad', 'repeat', 'reflect'];

/** HarfBuzz's paint and draw callbacks, bound to one instance; each glyph
 *  is read into a fresh list. */
export class GlyphPainter {
  private readonly hb: PaintExports;
  private readonly paintFuncs: number;
  private readonly drawFuncs: number;
  /** The operations of the glyph being read. */
  private ops: PaintOp[] = [];
  /** The path of the outline being drawn. */
  private path: GlyphPathCommand[] = [];
  /** The glyph being painted (for an SVG document, which holds several). */
  private glyph = 0;

  constructor(harfBuzz: HarfBuzz) {
    this.hb = harfBuzz.wasmExports as unknown as PaintExports;
    const hb = this.hb;
    const table = hb.__indirect_function_table;
    const add = (fn: (...args: number[]) => number | void, sig: Sig): number => {
      const index = table.length;
      table.grow(1);
      table.set(index, wasmFunction(fn, sig) as never);
      return index;
    };
    const set = (name: string, funcs: number, fn: (...args: number[]) => number | void, sig: Sig): void => {
      (hb[name] as (funcs: number, func: number, user: number, destroy: number) => void)(funcs, add(fn, sig), 0, 0);
    };
    const paint = hb.hb_paint_funcs_create();
    const push = (op: PaintOp) => this.ops.push(op);
    set('hb_paint_funcs_set_push_transform_func', paint, (_f, _d, xx, yx, xy, yy, dx, dy) => push({ op: 'pushTransform', m: [xx!, yx!, xy!, yy!, dx!, dy!] }), { params: 'iiffffffi', result: '' });
    set('hb_paint_funcs_set_pop_transform_func', paint, () => push({ op: 'popTransform' }), { params: 'iii', result: '' });
    set('hb_paint_funcs_set_push_clip_glyph_func', paint, (_f, _d, glyph, font) => push({ op: 'pushClipPath', path: this.outline(font!, glyph!) }), { params: 'iiiii', result: '' });
    set('hb_paint_funcs_set_push_clip_rectangle_func', paint, (_f, _d, x0, y0, x1, y1) => push({ op: 'pushClipRect', rect: [x0!, y0!, x1!, y1!] }), { params: 'iiffffi', result: '' });
    set('hb_paint_funcs_set_pop_clip_func', paint, () => push({ op: 'popClip' }), { params: 'iii', result: '' });
    set('hb_paint_funcs_set_color_func', paint, (_f, _d, foreground, color) => push({ op: 'solid', color: colorOf(color!, foreground !== 0) }), { params: 'iiiii', result: '' });
    set('hb_paint_funcs_set_push_group_func', paint, () => push({ op: 'pushGroup' }), { params: 'iii', result: '' });
    set('hb_paint_funcs_set_pop_group_func', paint, (_f, _d, mode) => push({ op: 'popGroup', mode: mode! }), { params: 'iiii', result: '' });
    set('hb_paint_funcs_set_linear_gradient_func', paint, (_f, _d, line, x0, y0, x1, y1, x2, y2) => {
      const { stops, extend } = this.colorLine(line!);
      push({ op: 'linear', stops, extend, points: [x0!, y0!, x1!, y1!, x2!, y2!] });
    }, { params: 'iiiffffffi', result: '' });
    set('hb_paint_funcs_set_radial_gradient_func', paint, (_f, _d, line, x0, y0, r0, x1, y1, r1) => {
      const { stops, extend } = this.colorLine(line!);
      push({ op: 'radial', stops, extend, circles: [x0!, y0!, r0!, x1!, y1!, r1!] });
    }, { params: 'iiiffffffi', result: '' });
    set('hb_paint_funcs_set_sweep_gradient_func', paint, (_f, _d, line, x0, y0, start, end) => {
      const { stops, extend } = this.colorLine(line!);
      push({ op: 'sweep', stops, extend, center: [x0!, y0!], angles: [start!, end!] });
    }, { params: 'iiiffffi', result: '' });
    set('hb_paint_funcs_set_image_func', paint, (_f, _d, blob, width, height, format) => {
      const kind = format === 0x706e6720 ? 'png' : format === 0x73766720 ? 'svg' : format === 0x42475241 ? 'bgra' : undefined;
      if (!kind) return 0;
      push({ op: 'image', format: kind, data: this.blobBytes(blob!), width: width!, height: height!, glyph: this.glyph });
      return 1;
    }, { params: 'iiiiiifii', result: 'i' });
    this.paintFuncs = paint;

    const draw = hb.hb_draw_funcs_create();
    const line = (cmd: GlyphPathCommand) => this.path.push(cmd);
    set('hb_draw_funcs_set_move_to_func', draw, (_f, _d, _s, x, y) => line(['M', x!, y!]), { params: 'iiiffi', result: '' });
    set('hb_draw_funcs_set_line_to_func', draw, (_f, _d, _s, x, y) => line(['L', x!, y!]), { params: 'iiiffi', result: '' });
    set('hb_draw_funcs_set_quadratic_to_func', draw, (_f, _d, _s, cx, cy, x, y) => line(['Q', cx!, cy!, x!, y!]), { params: 'iiiffffi', result: '' });
    set('hb_draw_funcs_set_cubic_to_func', draw, (_f, _d, _s, c1x, c1y, c2x, c2y, x, y) => line(['C', c1x!, c1y!, c2x!, c2y!, x!, y!]), { params: 'iiiffffffi', result: '' });
    set('hb_draw_funcs_set_close_path_func', draw, () => line(['Z']), { params: 'iiii', result: '' });
    this.drawFuncs = draw;
  }

  /** The outline of glyph `glyph` of the `hb_font_t` `font`. */
  private outline(font: number, glyph: number): GlyphPathCommand[] {
    const saved = this.path;
    this.path = [];
    this.hb.hb_font_draw_glyph(font, glyph, this.drawFuncs, 0);
    const out = this.path;
    this.path = saved;
    return out;
  }

  private colorLine(line: number): { stops: PaintStop[]; extend: PaintExtend } {
    const hb = this.hb;
    const total = hb.hb_color_line_get_color_stops(line, 0, 0, 0);
    const countPtr = hb.malloc(4 + total * 12);
    const stopsPtr = countPtr + 4;
    new DataView(hb.memory.buffer).setUint32(countPtr, total, true);
    hb.hb_color_line_get_color_stops(line, 0, countPtr, stopsPtr);
    const view = new DataView(hb.memory.buffer);
    const n = view.getUint32(countPtr, true);
    const stops: PaintStop[] = [];
    for (let i = 0; i < n; i++) {
      const at = stopsPtr + i * 12;
      stops.push({ offset: view.getFloat32(at, true), color: colorOf(view.getUint32(at + 8, true), view.getInt32(at + 4, true) !== 0) });
    }
    hb.free(countPtr);
    return { stops, extend: EXTENDS[hb.hb_color_line_get_extend(line)] ?? 'pad' };
  }

  private blobBytes(blob: number): Uint8Array {
    const hb = this.hb;
    const length = hb.hb_blob_get_length(blob);
    const at = hb.hb_blob_get_data(blob, 0);
    return length > 0 && at ? new Uint8Array(hb.memory.buffer, at, length).slice() : new Uint8Array(0);
  }

  /**
   * The drawing operations of glyph `glyph` of `font` (font units, y up),
   * in palette `palette` with `foreground` (`0xRRGGBBAA`) for the text's
   * colour: HarfBuzz paints a COLR glyph, else an SVG or a bitmap one,
   * else the outline in the foreground colour.
   */
  paint(font: HbFontHandle, glyph: number, palette = 0, foreground = 0x000000ff): PaintOp[] {
    this.ops = [];
    this.glyph = glyph;
    // `hb_color_t` is BGRA, blue in the high byte.
    const r = (foreground >>> 24) & 0xff;
    const g = (foreground >>> 16) & 0xff;
    const b = (foreground >>> 8) & 0xff;
    const a = foreground & 0xff;
    const bgra = ((b << 24) | (g << 16) | (r << 8) | a) >>> 0;
    this.hb.hb_font_paint_glyph(font.font, glyph, this.paintFuncs, 0, palette, bgra);
    const out = this.ops;
    this.ops = [];
    return out;
  }

  /** The outline of glyph `glyph` of `font`, font units, y up. */
  glyphPath(font: HbFontHandle, glyph: number): GlyphPathCommand[] {
    return this.outline(font.font, glyph);
  }
}

/** `hb_color_t` (BGRA, blue in the high byte) as a colour. */
function colorOf(color: number, foreground: boolean): PaintColor {
  const c = color >>> 0;
  return { b: (c >>> 24) & 0xff, g: (c >>> 16) & 0xff, r: (c >>> 8) & 0xff, a: c & 0xff, ...(foreground ? { foreground } : {}) };
}

const painters = new WeakMap<HarfBuzz, GlyphPainter>();

/** The glyph painter of a running HarfBuzz, made once. */
export function glyphPainter(harfBuzz: HarfBuzz): GlyphPainter {
  let painter = painters.get(harfBuzz);
  if (!painter) painters.set(harfBuzz, (painter = new GlyphPainter(harfBuzz)));
  return painter;
}
