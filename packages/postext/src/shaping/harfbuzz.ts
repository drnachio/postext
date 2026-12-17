/**
 * OpenType text shaping over the unified Rust `postext-wasm` module
 * (`rust/crates/shaping`: `rustybuzz` + `ttf-parser`, #2405).
 *
 * Keeps the `HarfBuzz` class and helper signatures 100% backward-compatible
 * with the former `harfbuzz.wasm` binding (#380, #1942), while eliminating
 * the external 444 KB `harfbuzz.wasm` file and network/CDN fetches.
 */

import { ensureWasmInstance, readyWasmInstance } from '../knuthPlass/wasm/engine.js';

/** The harfbuzzjs release whose `harfbuzz-subset.wasm` (`fontInstance.ts`)
 *  this package pins. */
export const HARFBUZZ_VERSION = '1.6.4';

/** Where a custom WebAssembly binary can come from: its URL, or its bytes. */
export type HarfBuzzWasmSource = string | URL | ArrayBuffer | ArrayBufferView;

/** One shaped glyph, as `hb_glyph_info_t` and `hb_glyph_position_t` give it. */
export interface HbGlyph {
  gid: number;
  cluster: number;
  xAdvance: number;
  yAdvance: number;
  xOffset: number;
  yOffset: number;
}

/** A face made from a font file: the font handle to shape with and its
 *  units per em. */
export interface HbFontHandle {
  readonly font: number;
  readonly upem: number;
}

export interface HbShapeRequest {
  direction: 'ltr' | 'rtl';
  /** ISO 15924 tag; guessed from the text when absent. */
  script?: string;
  /** BCP 47 tag. */
  language?: string;
  /** OpenType features and their values. */
  features?: readonly (readonly [tag: string, value: number])[];
}

/** A run measured by {@link HarfBuzz.measure}, in font units (y up). The
 *  ink fields are NaN unless ink was asked for, and for a run with no
 *  outline (spaces only). */
export interface HbRunMeasure {
  /** The sum of the glyphs' advances: design advances and GPOS. */
  advance: number;
  /** Ink: left and right from the run's start, top and bottom from the
   *  baseline. */
  inkLeft: number;
  inkRight: number;
  inkTop: number;
  inkBottom: number;
}

/** How {@link HarfBuzz.measure} shapes and spaces a run. */
export interface HbMeasureOptions {
  /** The run, as UTF-16 offsets into the text (the whole text by default). */
  from?: number;
  to?: number;
  /** From {@link HarfBuzz.script}, {@link HarfBuzz.language}; 0: guessed, none. */
  script?: number;
  language?: number;
  features?: HbFeatureSet | null;
  /** After every glyph cluster and after every space, font units. */
  letterSpacing?: number;
  wordSpacing?: number;
  /** Per UTF-16 unit: {@link HB_CLASS_INVISIBLE}, {@link HB_CLASS_SPACE}. */
  classes?: Uint8Array;
  /** Optional extra pair kerning callback between advancing glyphs, font units. */
  pairKern?: (left: number, right: number) => number;
  /** Also the box the outlines cover. */
  ink?: boolean;
  /** Shaped right to left; glyphs come in drawing order either way. */
  rtl?: boolean;
}

/** OpenType features interned once in WASM for {@link HarfBuzz.measure}. */
export interface HbFeatureSet {
  readonly ptr: number;
  readonly count: number;
}

/** {@link HbMeasureOptions.classes}: a character letter spacing skips. */
export const HB_CLASS_INVISIBLE = 1;
/** {@link HbMeasureOptions.classes}: a character word spacing follows. */
export const HB_CLASS_SPACE = 2;

/** Exports of `rust/crates/wasm/src/shaping.rs`. */
interface ShpExports {
  memory: WebAssembly.Memory;
  shp_bytes_buf(len: number): number;
  shp_text_buf(len: number): number;
  shp_classes_buf(len: number): number;
  shp_tags_buf(len: number): number;
  shp_u32_vals_buf(len: number): number;
  shp_f32_vals_buf(len: number): number;
  shp_create_face(len: number, faceIndex: number): number;
  shp_destroy_face(faceId: number): void;
  shp_face_upem(faceId: number): number;
  shp_create_font(faceId: number): number;
  shp_destroy_font(fontId: number): void;
  shp_set_variations(fontId: number, count: number): number;
  shp_intern_language(len: number): number;
  shp_intern_features(count: number): number;
  shp_has_glyph(fontId: number, cp: number): number;
  shp_shape(
    fontId: number,
    textLen: number,
    from: number,
    to: number,
    dir: number,
    scriptTag: number,
    langId: number,
    featId: number,
    clusterLevel: number,
    flags: number,
    replaceCtrl: number,
  ): number;
  shp_shape_out_ptr(): number;
  shp_measure(
    fontId: number,
    textLen: number,
    from: number,
    to: number,
    dir: number,
    scriptTag: number,
    langId: number,
    featId: number,
    letterSpacing: number,
    wordSpacing: number,
    hasClasses: number,
    ink: number,
  ): number;
  shp_measure_out_ptr(): number;
  shp_measure_advance(
    fontId: number,
    textLen: number,
    from: number,
    to: number,
    dir: number,
    scriptTag: number,
    langId: number,
    featId: number,
  ): number;
  shp_glyph_extents(fontId: number, glyphId: number): number;
  shp_extents_out_ptr(): number;
}

const GLYPH_STRIDE = 6;
/** HarfBuzz table version corresponding to `otLanguageData.ts` (#764). */
const SHAPER_VERSION = '15.0.0';

function hbTag(tag: string): number {
  return (
    ((tag.charCodeAt(0) & 0xff) << 24)
    | ((tag.charCodeAt(1) & 0xff) << 16)
    | ((tag.charCodeAt(2) & 0xff) << 8)
    | (tag.charCodeAt(3) & 0xff)
  ) >>> 0;
}

function isShpExports(exports: WebAssembly.Exports): exports is WebAssembly.Exports & ShpExports {
  return typeof (exports as Partial<ShpExports>).shp_create_face === 'function';
}

function isWasmBytes(wasm: BufferSource): boolean {
  const bytes = ArrayBuffer.isView(wasm)
    ? new Uint8Array(wasm.buffer, wasm.byteOffset, wasm.byteLength)
    : new Uint8Array(wasm);
  return bytes.length > 8 && bytes[0] === 0 && bytes[1] === 0x61 && bytes[2] === 0x73 && bytes[3] === 0x6d;
}

/** A running OpenType shaper over the unified Rust `postext-wasm` module. */
export class HarfBuzz {
  private readonly shp: ShpExports;
  private readonly fontToFace = new Map<number, number>();
  private readonly languages = new Map<string, number>();
  private readonly shapeFeatureIds = new Map<string, number>();

  private readonly faces = new FinalizationRegistry<{ face: number; font: number }>((f) => {
    this.fontToFace.delete(f.font);
    this.shp.shp_destroy_font(f.font);
    this.shp.shp_destroy_face(f.face);
  });

  private readonly subFonts = new FinalizationRegistry<number>((font) => {
    this.fontToFace.delete(font);
    this.shp.shp_destroy_font(font);
  });

  /** Cached typed-array views over `shp.memory.buffer`, refreshed only when
   *  `WebAssembly.Memory.grow()` replaces the backing `ArrayBuffer`. */
  private heapBuf: ArrayBuffer | null = null;
  private heapU8!: Uint8Array;
  private heapU16!: Uint16Array;
  private heapI32!: Int32Array;
  private heapU32!: Uint32Array;
  private heapF32!: Float32Array;
  private heapF64!: Float64Array;
  private textPtr = 0;
  private textCap = 0;
  private classesPtr = 0;
  private classesCap = 0;
  private measureOutOff = -1;

  constructor(exports: WebAssembly.Exports) {
    if (!isShpExports(exports)) {
      throw new Error('HarfBuzz: WebAssembly instance is missing postext shaping exports');
    }
    this.shp = exports;
  }

  /** The instance's exports, for `harfbuzzPaint.ts`. */
  get wasmExports(): WebAssembly.Exports {
    return this.shp as unknown as WebAssembly.Exports;
  }

  private syncHeap(): void {
    const buf = this.shp.memory.buffer;
    if (buf === this.heapBuf) return;
    this.heapBuf = buf;
    this.heapU8 = new Uint8Array(buf);
    this.heapU16 = new Uint16Array(buf);
    this.heapI32 = new Int32Array(buf);
    this.heapU32 = new Uint32Array(buf);
    this.heapF32 = new Float32Array(buf);
    this.heapF64 = new Float64Array(buf);
  }

  private stageText(text: string): number {
    const n = text.length;
    if (n > this.textCap) {
      this.textCap = Math.max(n, 256);
      this.textPtr = this.shp.shp_text_buf(this.textCap);
    }
    this.syncHeap();
    const u16 = this.heapU16;
    const off = this.textPtr >>> 1;
    for (let i = 0; i < n; i++) u16[off + i] = text.charCodeAt(i);
    return n;
  }

  /** Shaper version string (`15.0.0`, aligned with `otLanguageData.ts`). */
  version(): string {
    return SHAPER_VERSION;
  }

  /**
   * Opens a face for the font file `bytes` (face index 0). Freed when `owner`
   * is garbage-collected.
   */
  openFont(bytes: Uint8Array, owner: object): HbFontHandle {
    const shp = this.shp;
    const ptr = shp.shp_bytes_buf(bytes.byteLength);
    this.syncHeap();
    this.heapU8.set(bytes, ptr);
    const face = shp.shp_create_face(bytes.byteLength, 0);
    const font = face ? shp.shp_create_font(face) : 0;
    const upem = face ? shp.shp_face_upem(face) : 0;
    if (face && font) {
      this.fontToFace.set(font, face);
      this.faces.register(owner, { face, font });
    }
    return { font, upem };
  }

  /**
   * `font` at a point of its design space (`[['wght', 650]]`): shares the
   * underlying font bytes with zero duplication. Freed when `owner` is collected.
   */
  varied(font: HbFontHandle, variations: readonly (readonly [tag: string, value: number])[], owner: object): HbFontHandle {
    const shp = this.shp;
    const face = this.fontToFace.get(font.font) ?? 0;
    const sub = face ? shp.shp_create_font(face) : 0;
    if (sub) {
      const n = variations.length;
      if (n > 0) {
        const tPtr = shp.shp_tags_buf(n);
        const vPtr = shp.shp_f32_vals_buf(n);
        this.syncHeap();
        const tOff = tPtr >>> 2;
        const vOff = vPtr >>> 2;
        for (let i = 0; i < n; i++) {
          const [tag, value] = variations[i]!;
          this.heapU32[tOff + i] = hbTag(tag);
          this.heapF32[vOff + i] = value;
        }
        shp.shp_set_variations(sub, n);
      }
      this.fontToFace.set(sub, face);
      this.subFonts.register(owner, sub);
    }
    return { font: sub, upem: font.upem };
  }

  /** Interns a BCP 47 language tag and returns its handle (`0` for empty). */
  language(tag: string): number {
    if (!tag) return 0;
    let handle = this.languages.get(tag);
    if (handle === undefined) {
      const ptr = this.shp.shp_bytes_buf(tag.length);
      this.syncHeap();
      const u8 = this.heapU8;
      for (let i = 0; i < tag.length; i++) u8[ptr + i] = tag.charCodeAt(i) & 0x7f;
      handle = this.shp.shp_intern_language(tag.length);
      this.languages.set(tag, handle);
    }
    return handle;
  }

  /** Encodes an ISO 15924 script tag (`Latn`) as its 4-byte tag integer. */
  script(tag: string): number {
    return tag.length === 4 ? hbTag(tag) : 0;
  }

  /** Interns `features` once in WASM for reuse across {@link measure} calls. */
  featureSet(features: readonly (readonly [tag: string, value: number])[]): HbFeatureSet {
    const n = features.length;
    if (n === 0) return { ptr: 0, count: 0 };
    const tPtr = this.shp.shp_tags_buf(n);
    const vPtr = this.shp.shp_u32_vals_buf(n);
    this.syncHeap();
    const tOff = tPtr >>> 2;
    const vOff = vPtr >>> 2;
    for (let i = 0; i < n; i++) {
      const [tag, value] = features[i]!;
      this.heapU32[tOff + i] = hbTag(tag);
      this.heapU32[vOff + i] = value >>> 0;
    }
    const id = this.shp.shp_intern_features(n);
    return { ptr: id, count: n };
  }

  private shapeFeatureId(features: readonly (readonly [tag: string, value: number])[] | undefined): number {
    if (!features || features.length === 0) return 0;
    let key = '';
    for (let i = 0; i < features.length; i++) {
      if (i > 0) key += ',';
      key += `${features[i]![0]}=${features[i]![1]}`;
    }
    let id = this.shapeFeatureIds.get(key);
    if (id === undefined) {
      id = this.featureSet(features).ptr;
      this.shapeFeatureIds.set(key, id);
    }
    return id;
  }

  /** Whether `font` maps Unicode code point `cp` to a glyph of its own. */
  hasGlyph(font: HbFontHandle, cp: number): boolean {
    return this.shp.shp_has_glyph(font.font, cp >>> 0) !== 0;
  }

  /** Shape `text` (one bidi run) with `font`. Glyphs in visual order;
   *  clusters are UTF-16 offsets, a letter and its marks one cluster. */
  shape(font: HbFontHandle, text: string, request: HbShapeRequest): HbGlyph[] {
    const n16 = this.stageText(text);
    const dir = request.direction === 'rtl' ? 1 : 0;
    const scriptTag = request.script ? this.script(request.script) : 0;
    const langId = request.language ? this.language(request.language) : 0;
    const featId = this.shapeFeatureId(request.features);
    const count = this.shp.shp_shape(font.font, n16, 0, n16, dir, scriptTag, langId, featId, 0, 0, 0);
    if (count === 0) return [];
    const outPtr = this.shp.shp_shape_out_ptr();
    this.syncHeap();
    const i32 = this.heapI32;
    const base = outPtr >>> 2;
    const glyphs: HbGlyph[] = new Array(count);
    for (let i = 0; i < count; i++) {
      const o = base + i * GLYPH_STRIDE;
      glyphs[i] = {
        gid: i32[o]! >>> 0,
        cluster: i32[o + 1]! >>> 0,
        xAdvance: i32[o + 2]!,
        yAdvance: i32[o + 3]!,
        xOffset: i32[o + 4]!,
        yOffset: i32[o + 5]!,
      };
    }
    return glyphs;
  }

  /**
   * Shape `text.slice(o.from, o.to)` with `font`, the rest of `text` as
   * context, and sum its advances, spacing and optional ink bounds in font units.
   */
  measure(font: HbFontHandle, text: string, o: HbMeasureOptions = {}): HbRunMeasure {
    const shp = this.shp;
    const n16 = this.stageText(text);
    const from = o.from ?? 0;
    const to = o.to ?? n16;
    const dir = o.rtl === true ? 1 : 0;
    const scriptTag = o.script ?? 0;
    const langId = o.language ?? 0;
    const featId = o.features?.ptr ?? 0;
    const letterSpacing = o.letterSpacing ?? 0;
    const wordSpacing = o.wordSpacing ?? 0;
    const classes = o.classes;
    const ink = o.ink === true;

    if (!o.pairKern) {
      if (!ink && letterSpacing === 0 && wordSpacing === 0) {
        const advance = shp.shp_measure_advance(font.font, n16, from, to, dir, scriptTag, langId, featId);
        return { advance, inkLeft: NaN, inkRight: NaN, inkTop: NaN, inkBottom: NaN };
      }
      let hasClasses = 0;
      if (classes && (letterSpacing !== 0 || wordSpacing !== 0)) {
        const cLen = Math.min(classes.length, n16);
        if (cLen > this.classesCap) {
          this.classesCap = Math.max(cLen, 256);
          this.classesPtr = shp.shp_classes_buf(this.classesCap);
          this.syncHeap();
        }
        this.heapU8.set(cLen === classes.length ? classes : classes.subarray(0, cLen), this.classesPtr);
        hasClasses = 1;
      }
      shp.shp_measure(
        font.font,
        n16,
        from,
        to,
        dir,
        scriptTag,
        langId,
        featId,
        letterSpacing,
        wordSpacing,
        hasClasses,
        ink ? 1 : 0,
      );
      if (this.measureOutOff < 0) {
        this.measureOutOff = shp.shp_measure_out_ptr() >>> 3;
      }
      this.syncHeap();
      const f64 = this.heapF64;
      const base = this.measureOutOff;
      return {
        advance: f64[base]!,
        inkLeft: f64[base + 1]!,
        inkRight: f64[base + 2]!,
        inkTop: f64[base + 3]!,
        inkBottom: f64[base + 4]!,
      };
    }

    // Explicit `pairKern` callback path: shape into flat buffer and accumulate in JS.
    const count = shp.shp_shape(font.font, n16, from, to, dir, scriptTag, langId, featId, 1, 0, 1);
    const outPtr = shp.shp_shape_out_ptr();
    this.syncHeap();
    let i32 = this.heapI32;
    let base = outPtr >>> 2;
    const pairKern = o.pairKern;
    let lastGid = -1;
    let pen = 0;
    let spacing = 0;
    let clusters = 0;
    let spaces = 0;
    let previous = -1;
    let left = Infinity;
    let right = -Infinity;
    let top = -Infinity;
    let bottom = Infinity;
    for (let i = 0; i < count; i++) {
      const idx = base + i * GLYPH_STRIDE;
      const gid = i32[idx]! >>> 0;
      const cluster = i32[idx + 1]! >>> 0;
      const xAdvance = i32[idx + 2]!;
      const xOffset = i32[idx + 4]!;
      const yOffset = i32[idx + 5]!;
      if (cluster !== previous) {
        spacing = clusters * letterSpacing + spaces * wordSpacing;
        previous = cluster;
        const cls = classes ? classes[cluster]! : 0;
        if ((cls & HB_CLASS_INVISIBLE) === 0) clusters++;
        if ((cls & HB_CLASS_SPACE) !== 0) spaces++;
      }
      if (xAdvance !== 0) {
        if (lastGid >= 0) pen += pairKern(lastGid, gid);
        lastGid = gid;
      }
      if (ink && shp.shp_glyph_extents(font.font, gid) !== 0) {
        const extOff = shp.shp_extents_out_ptr() >>> 2;
        this.syncHeap();
        i32 = this.heapI32;
        base = shp.shp_shape_out_ptr() >>> 2;
        const xb = i32[extOff]!;
        const yb = i32[extOff + 1]!;
        const w = i32[extOff + 2]!;
        const h = i32[extOff + 3]!;
        const penI = pen + spacing + xOffset;
        left = Math.min(left, penI + xb);
        right = Math.max(right, penI + xb + w);
        top = Math.max(top, yOffset + yb);
        bottom = Math.min(bottom, yOffset + yb + h);
      }
      pen += xAdvance;
    }
    const advance = pen + clusters * letterSpacing + spaces * wordSpacing;
    if (!ink || left === Infinity) return { advance, inkLeft: NaN, inkRight: NaN, inkTop: NaN, inkBottom: NaN };
    return { advance, inkLeft: left, inkRight: right, inkTop: top, inkBottom: bottom };
  }
}

let sharedShaper: HarfBuzz | null = null;

function shaperFromShared(inst: WebAssembly.Instance): HarfBuzz {
  if (!sharedShaper || sharedShaper.wasmExports !== inst.exports) {
    sharedShaper = new HarfBuzz(inst.exports);
  }
  return sharedShaper;
}

/** Instantiate the shaper asynchronously. Uses the embedded unified
 *  `postext-wasm` module when `wasm` is omitted (or a legacy binary is passed). */
export async function instantiateHarfBuzz(wasm?: BufferSource): Promise<HarfBuzz> {
  if (wasm !== undefined) {
    if (!isWasmBytes(wasm)) throw new Error('not a WebAssembly file');
    try {
      const { instance } = await WebAssembly.instantiate(wasm, {});
      if (isShpExports(instance.exports)) return new HarfBuzz(instance.exports);
    } catch {
      // Custom binary may be a legacy harfbuzz.wasm needing Emscripten imports;
      // serve via the embedded unified postext-wasm shaper.
    }
  }
  return shaperFromShared(await ensureWasmInstance());
}

/** Instantiate the shaper synchronously (Node, Bun, or Worker). Uses the
 *  embedded unified `postext-wasm` module when `wasm` is omitted. */
export function instantiateHarfBuzzSync(wasm?: BufferSource): HarfBuzz {
  if (wasm !== undefined) {
    if (!isWasmBytes(wasm)) throw new Error('not a WebAssembly file');
    try {
      const instance = new WebAssembly.Instance(new WebAssembly.Module(wasm), {});
      if (isShpExports(instance.exports)) return new HarfBuzz(instance.exports);
    } catch {
      // Fall through to embedded unified postext-wasm shaper.
    }
  }
  const inst = readyWasmInstance();
  if (!inst) throw new Error('postext-wasm: synchronous WebAssembly compilation unavailable');
  return shaperFromShared(inst);
}
