// Colour glyphs and outlines read from `postext-wasm` (`rust/crates/shaping/src/paint.rs`,
// #2015, #2405): COLRv1/COLRv0, SVG-in-OpenType, PNG bitmap strikes, or outline
// fallback in font units with y up.

import type { HarfBuzz, HbFontHandle } from './harfbuzz.js';

/** A path command in font units: move, line, quadratic, cubic, close. */
export type GlyphPathCommand =
  | readonly ['M', number, number]
  | readonly ['L', number, number]
  | readonly ['Q', number, number, number, number]
  | readonly ['C', number, number, number, number, number, number]
  | readonly ['Z'];

/** A colour as the painter gives it, 0–255 a channel; `foreground` is the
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

/** How a gradient goes on past its stops. */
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

interface PaintExports {
  memory: WebAssembly.Memory;
  shp_glyph_outline(fontId: number, glyphId: number): number;
  shp_outline_cmds_ptr(): number;
  shp_outline_coords_ptr(): number;
  shp_paint_glyph(fontId: number, glyphId: number, palette: number, foregroundRgba: number): number;
  shp_paint_ops_ptr(): number;
  shp_paint_floats_ptr(): number;
  shp_paint_stops_ptr(): number;
  shp_paint_path_cmds_ptr(): number;
  shp_paint_path_coords_ptr(): number;
  shp_paint_blobs_ptr(): number;
}

const PATH_MOVE = 0;
const PATH_LINE = 1;
const PATH_QUAD = 2;
const PATH_CUBIC = 3;
const PATH_CLOSE = 4;

const OP_PUSH_TRANSFORM = 0;
const OP_POP_TRANSFORM = 1;
const OP_PUSH_CLIP_PATH = 2;
const OP_PUSH_CLIP_RECT = 3;
const OP_POP_CLIP = 4;
const OP_SOLID = 5;
const OP_LINEAR = 6;
const OP_RADIAL = 7;
const OP_SWEEP = 8;
const OP_PUSH_GROUP = 9;
const OP_POP_GROUP = 10;
const OP_IMAGE = 11;

const EXTENDS: readonly PaintExtend[] = ['pad', 'repeat', 'reflect'];
const f32BitsBuf = new ArrayBuffer(4);
const f32BitsU32 = new Uint32Array(f32BitsBuf);
const f32BitsF32 = new Float32Array(f32BitsBuf);

function bitsToF32(bits: number): number {
  f32BitsU32[0] = bits >>> 0;
  return f32BitsF32[0]!;
}

function rgbaColor(rgba: number, foreground: boolean): PaintColor {
  const c = rgba >>> 0;
  return {
    r: (c >>> 24) & 0xff,
    g: (c >>> 16) & 0xff,
    b: (c >>> 8) & 0xff,
    a: c & 0xff,
    ...(foreground ? { foreground } : {}),
  };
}

function decodePath(cmds: Uint8Array, cmdOff: number, cmdLen: number, coords: Float32Array, coordOff: number): GlyphPathCommand[] {
  const out: GlyphPathCommand[] = new Array(cmdLen);
  let c = coordOff;
  for (let i = 0; i < cmdLen; i++) {
    switch (cmds[cmdOff + i]) {
      case PATH_MOVE:
        out[i] = ['M', coords[c]!, coords[c + 1]!];
        c += 2;
        break;
      case PATH_LINE:
        out[i] = ['L', coords[c]!, coords[c + 1]!];
        c += 2;
        break;
      case PATH_QUAD:
        out[i] = ['Q', coords[c]!, coords[c + 1]!, coords[c + 2]!, coords[c + 3]!];
        c += 4;
        break;
      case PATH_CUBIC:
        out[i] = ['C', coords[c]!, coords[c + 1]!, coords[c + 2]!, coords[c + 3]!, coords[c + 4]!, coords[c + 5]!];
        c += 6;
        break;
      case PATH_CLOSE:
      default:
        out[i] = ['Z'];
        break;
    }
  }
  return out;
}

function decodeStops(stopsU32: Uint32Array, base: number, stopOff: number, count: number): PaintStop[] {
  const stops: PaintStop[] = new Array(count);
  for (let i = 0; i < count; i++) {
    const at = base + (stopOff + i) * 2;
    stops[i] = { offset: bitsToF32(stopsU32[at]!), color: rgbaColor(stopsU32[at + 1]!, false) };
  }
  return stops;
}

/** Colour glyph painter and outline reader bound to one `HarfBuzz` instance. */
export class GlyphPainter {
  private readonly shp: PaintExports;

  constructor(harfBuzz: HarfBuzz) {
    this.shp = harfBuzz.wasmExports as unknown as PaintExports;
  }

  /**
   * The drawing operations of glyph `glyph` of `font` (font units, y up),
   * in palette `palette` with `foreground` (`0xRRGGBBAA`) for the text's
   * colour: paints a COLR glyph, else an SVG or a bitmap one, else the
   * outline in the foreground colour.
   */
  paint(font: HbFontHandle, glyph: number, palette = 0, foreground = 0x000000ff): PaintOp[] {
    const shp = this.shp;
    const wordLen = shp.shp_paint_glyph(font.font, glyph, palette, foreground >>> 0);
    if (wordLen === 0) return [];
    const buf = shp.memory.buffer;
    const u32 = new Uint32Array(buf);
    const f32 = new Float32Array(buf);
    const u8 = new Uint8Array(buf);
    const opsBase = shp.shp_paint_ops_ptr() >>> 2;
    const floatsBase = shp.shp_paint_floats_ptr() >>> 2;
    const stopsBase = shp.shp_paint_stops_ptr() >>> 2;
    const cmdsBase = shp.shp_paint_path_cmds_ptr();
    const coordsBase = shp.shp_paint_path_coords_ptr() >>> 2;
    const blobsBase = shp.shp_paint_blobs_ptr();

    const out: PaintOp[] = [];
    let i = 0;
    while (i < wordLen) {
      const op = u32[opsBase + i++]!;
      switch (op) {
        case OP_PUSH_TRANSFORM: {
          const f = floatsBase + u32[opsBase + i++]!;
          out.push({ op: 'pushTransform', m: [f32[f]!, f32[f + 1]!, f32[f + 2]!, f32[f + 3]!, f32[f + 4]!, f32[f + 5]!] });
          break;
        }
        case OP_POP_TRANSFORM:
          out.push({ op: 'popTransform' });
          break;
        case OP_PUSH_CLIP_PATH: {
          const cmdOff = u32[opsBase + i++]!;
          const cmdLen = u32[opsBase + i++]!;
          const coordOff = u32[opsBase + i++]!;
          out.push({ op: 'pushClipPath', path: decodePath(u8, cmdsBase + cmdOff, cmdLen, f32, coordsBase + coordOff) });
          break;
        }
        case OP_PUSH_CLIP_RECT: {
          const f = floatsBase + u32[opsBase + i++]!;
          out.push({ op: 'pushClipRect', rect: [f32[f]!, f32[f + 1]!, f32[f + 2]!, f32[f + 3]!] });
          break;
        }
        case OP_POP_CLIP:
          out.push({ op: 'popClip' });
          break;
        case OP_SOLID: {
          const rgba = u32[opsBase + i++]!;
          const fg = u32[opsBase + i++]! !== 0;
          out.push({ op: 'solid', color: rgbaColor(rgba, fg) });
          break;
        }
        case OP_LINEAR: {
          const f = floatsBase + u32[opsBase + i++]!;
          const ext = EXTENDS[u32[opsBase + i++]!] ?? 'pad';
          const stopOff = u32[opsBase + i++]!;
          const stopLen = u32[opsBase + i++]!;
          out.push({
            op: 'linear',
            stops: decodeStops(u32, stopsBase, stopOff, stopLen),
            extend: ext,
            points: [f32[f]!, f32[f + 1]!, f32[f + 2]!, f32[f + 3]!, f32[f + 4]!, f32[f + 5]!],
          });
          break;
        }
        case OP_RADIAL: {
          const f = floatsBase + u32[opsBase + i++]!;
          const ext = EXTENDS[u32[opsBase + i++]!] ?? 'pad';
          const stopOff = u32[opsBase + i++]!;
          const stopLen = u32[opsBase + i++]!;
          out.push({
            op: 'radial',
            stops: decodeStops(u32, stopsBase, stopOff, stopLen),
            extend: ext,
            circles: [f32[f]!, f32[f + 1]!, f32[f + 2]!, f32[f + 3]!, f32[f + 4]!, f32[f + 5]!],
          });
          break;
        }
        case OP_SWEEP: {
          const f = floatsBase + u32[opsBase + i++]!;
          const ext = EXTENDS[u32[opsBase + i++]!] ?? 'pad';
          const stopOff = u32[opsBase + i++]!;
          const stopLen = u32[opsBase + i++]!;
          out.push({
            op: 'sweep',
            stops: decodeStops(u32, stopsBase, stopOff, stopLen),
            extend: ext,
            center: [f32[f]!, f32[f + 1]!],
            angles: [f32[f + 2]!, f32[f + 3]!],
          });
          break;
        }
        case OP_PUSH_GROUP:
          out.push({ op: 'pushGroup' });
          break;
        case OP_POP_GROUP:
          out.push({ op: 'popGroup', mode: u32[opsBase + i++]! });
          break;
        case OP_IMAGE: {
          const fmtCode = u32[opsBase + i++]!;
          const width = u32[opsBase + i++]!;
          const height = u32[opsBase + i++]!;
          const blobOff = u32[opsBase + i++]!;
          const blobLen = u32[opsBase + i++]!;
          const format = fmtCode === 1 ? 'svg' : 'png';
          const data = u8.slice(blobsBase + blobOff, blobsBase + blobOff + blobLen);
          out.push({ op: 'image', format, data, width, height, glyph });
          break;
        }
        default:
          i = wordLen;
          break;
      }
    }
    return out;
  }

  /** The outline of glyph `glyph` of `font`, font units, y up. */
  glyphPath(font: HbFontHandle, glyph: number): GlyphPathCommand[] {
    const shp = this.shp;
    const cmdLen = shp.shp_glyph_outline(font.font, glyph);
    if (cmdLen === 0) return [];
    const buf = shp.memory.buffer;
    return decodePath(
      new Uint8Array(buf),
      shp.shp_outline_cmds_ptr(),
      cmdLen,
      new Float32Array(buf),
      shp.shp_outline_coords_ptr() >>> 2,
    );
  }
}

const painters = new WeakMap<HarfBuzz, GlyphPainter>();

/** The glyph painter of a running HarfBuzz, made once. */
export function glyphPainter(harfBuzz: HarfBuzz): GlyphPainter {
  let painter = painters.get(harfBuzz);
  if (!painter) painters.set(harfBuzz, (painter = new GlyphPainter(harfBuzz)));
  return painter;
}
