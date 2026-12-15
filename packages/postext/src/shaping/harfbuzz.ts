/**
 * HarfBuzz from its WebAssembly binary, without the Emscripten glue
 * (issue #380).
 *
 * harfbuzzjs ships `harfbuzz.wasm` with a JavaScript module that loads it,
 * and that module works out where it runs from `process`: in Node it
 * imports `module` to read the file. A CDN that compiles packages for the
 * browser (esm.sh) defines a `process` of its own, so in a page that
 * imports postext-pdf from it the glue took the Node path and threw, and
 * every Arabic PDF fell back to fontkit, its marks unplaced.
 *
 * The binary needs very little from its host: five imports (a heap that
 * grows, an abort, a timer and an exit Emscripten never calls for
 * shaping), and the static constructors run once. This module provides
 * them and binds the dozen `hb_*` functions postext-pdf shapes with, so
 * HarfBuzz loads the same way in Node, a page, a Worker and a bundle.
 *
 * The binary is taken from, in order: the source the caller gave
 * (`RenderToPdfOptions.harfbuzzWasm`); `harfbuzz.wasm` beside this module
 * (the build copies it into `dist`; a bundler sees the literal
 * `new URL(…, import.meta.url)` and emits it as an asset; Node reads the
 * file); in the source tree, the harfbuzzjs package itself; and, for a
 * page whose CDN rebuilt the module somewhere else (esm.sh puts it under
 * `/es2022/`, where no `.wasm` sits beside it), the same harfbuzzjs
 * release from jsDelivr, then from esm.sh.
 */

/** The harfbuzzjs release whose `harfbuzz.wasm` this binding is written
 *  for, and fetched from a CDN when no copy sits beside the module. A test
 *  keeps it equal to the installed package. */
export const HARFBUZZ_VERSION = '1.6.4';

/** Where the binary can come from: its URL, or its bytes. */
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

/** A face made from a font file: the `hb_font_t` to shape with and its
 *  units per em. */
export interface HbFontHandle {
  readonly font: number;
  readonly upem: number;
}

export interface HbShapeRequest {
  direction: 'ltr' | 'rtl';
  /** ISO 15924 tag; HarfBuzz guesses it from the text when absent. */
  script?: string;
  /** BCP 47 tag. */
  language?: string;
  /** OpenType features and their values. */
  features?: readonly (readonly [tag: string, value: number])[];
}

interface HbExports {
  memory: WebAssembly.Memory;
  __wasm_call_ctors(): void;
  malloc(size: number): number;
  free(ptr: number): void;
  hb_blob_create(data: number, length: number, mode: number, userData: number, destroy: number): number;
  hb_blob_destroy(blob: number): void;
  hb_face_create(blob: number, index: number): number;
  hb_face_destroy(face: number): void;
  hb_face_get_upem(face: number): number;
  hb_font_create(face: number): number;
  hb_font_destroy(font: number): void;
  hb_font_create_sub_font(parent: number): number;
  hb_font_get_face(font: number): number;
  hb_font_set_variations(font: number, variations: number, count: number): void;
  hb_buffer_create(): number;
  hb_buffer_reset(buffer: number): void;
  hb_buffer_set_cluster_level(buffer: number, level: number): void;
  hb_buffer_add_utf16(buffer: number, text: number, textLength: number, itemOffset: number, itemLength: number): void;
  hb_buffer_guess_segment_properties(buffer: number): void;
  hb_buffer_set_direction(buffer: number, direction: number): void;
  hb_buffer_set_script(buffer: number, script: number): void;
  hb_buffer_set_language(buffer: number, language: number): void;
  hb_script_from_string(str: number, length: number): number;
  hb_language_from_string(str: number, length: number): number;
  hb_buffer_get_length(buffer: number): number;
  hb_buffer_get_glyph_infos(buffer: number, length: number): number;
  hb_buffer_get_glyph_positions(buffer: number, length: number): number;
  hb_shape(font: number, buffer: number, features: number, numFeatures: number): void;
  hb_version_string(): number;
  hb_font_get_nominal_glyph(font: number, unicode: number, glyph: number): number;
  hb_font_get_glyph_extents(font: number, glyph: number, extents: number): number;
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
  /** Kerning between two glyphs that advance (ids), font units: the
   *  legacy `kern` table, which this HarfBuzz build skips. */
  pairKern?: (left: number, right: number) => number;
  /** Also the box the outlines cover. */
  ink?: boolean;
  /** Shaped right to left; glyphs come in drawing order either way. */
  rtl?: boolean;
}

/** OpenType features encoded once in the heap for {@link HarfBuzz.measure}. */
export interface HbFeatureSet {
  readonly ptr: number;
  readonly count: number;
}

// hb-common.h, hb-buffer.h, hb-blob.h.
const HB_DIRECTION_LTR = 4;
const HB_DIRECTION_RTL = 5;
const HB_BUFFER_CLUSTER_LEVEL_MONOTONE_GRAPHEMES = 0;
const HB_BUFFER_CLUSTER_LEVEL_MONOTONE_CHARACTERS = 1;
/** {@link HbMeasureOptions.classes}: a character letter spacing skips. */
export const HB_CLASS_INVISIBLE = 1;
/** {@link HbMeasureOptions.classes}: a character word spacing follows. */
export const HB_CLASS_SPACE = 2;
const HB_MEMORY_MODE_READONLY = 1;
/** `hb_feature_t`: tag, value, start, end, four `uint32`. */
const FEATURE_BYTES = 16;
const FEATURE_GLOBAL_END = 0xffffffff;
/** `hb_glyph_info_t` and `hb_glyph_position_t` are five 32-bit words each. */
const GLYPH_WORDS = 5;
/** The heap's ceiling, as Emscripten built it (`getHeapMax`). */
const HEAP_MAX = 2 ** 31;
const WASM_PAGE = 65536;

function hbTag(tag: string): number {
  return ((tag.charCodeAt(0) & 0xff) << 24 | (tag.charCodeAt(1) & 0xff) << 16 | (tag.charCodeAt(2) & 0xff) << 8 | (tag.charCodeAt(3) & 0xff)) >>> 0;
}

/** A running HarfBuzz: one WebAssembly instance and one shaping buffer. */
export class HarfBuzz {
  private readonly hb: HbExports;
  private readonly buffer: number;
  /** Frees a face's memory once the font file it was made from is
   *  collected (the caller keys faces by the file's bytes). */
  private readonly faces = new FinalizationRegistry<{ data: number; face: number; font: number }>((f) => {
    this.glyphExtents.delete(f.font);
    this.hb.hb_font_destroy(f.font);
    this.hb.hb_face_destroy(f.face);
    this.hb.free(f.data);
  });

  private readonly subFonts = new FinalizationRegistry<number>((font) => {
    this.glyphExtents.delete(font);
    this.hb.hb_font_destroy(font);
  });

  /** Cached typed-array views over `hb.memory.buffer`, refreshed only when
   *  `WebAssembly.Memory.grow()` replaces the backing `ArrayBuffer` (#2221). */
  private heapBuf: ArrayBuffer | null = null;
  private heapU8!: Uint8Array;
  private heapU16!: Uint16Array;
  private heapI32!: Int32Array;
  private heapU32!: Uint32Array;
  /** Per `hb_font_t` pointer → flat glyph-extents table (`seen`: 0 unknown,
   *  1 outline in `data[gid*4..+3]`, 2 empty/missing). Cleared on destroy. */
  private readonly glyphExtents = new Map<number, { seen: Uint8Array; data: Int32Array }>();

  constructor(hb: HbExports) {
    this.hb = hb;
    this.buffer = hb.hb_buffer_create();
  }

  /** The instance's exports, for the modules that bind more of HarfBuzz
   *  (`harfbuzzPaint.ts`). */
  get wasmExports(): WebAssembly.Exports {
    return this.hb as unknown as WebAssembly.Exports;
  }

  private syncHeap(): void {
    const buf = this.hb.memory.buffer;
    if (buf === this.heapBuf) return;
    this.heapBuf = buf;
    this.heapU8 = new Uint8Array(buf);
    this.heapU16 = new Uint16Array(buf);
    this.heapI32 = new Int32Array(buf);
    this.heapU32 = new Uint32Array(buf);
  }

  /** The heap as bytes. Cached across calls; refreshed after `memory.grow()`. */
  private get u8(): Uint8Array {
    this.syncHeap();
    return this.heapU8;
  }

  /** Copy `str` (ASCII: a script or language tag) into the heap, NUL
   *  terminated; the caller frees it. */
  private ascii(str: string): number {
    const ptr = this.hb.malloc(str.length + 1);
    const u8 = this.u8;
    for (let i = 0; i < str.length; i++) u8[ptr + i] = str.charCodeAt(i) & 0x7f;
    u8[ptr + str.length] = 0;
    return ptr;
  }

  /** The HarfBuzz the binary was built from (`14.5.0`): the table of
   *  OpenType language tags (`otLanguageData.ts`) is read from one, and a
   *  test keeps the two the same. */
  version(): string {
    const u8 = this.u8;
    let version = '';
    for (let at = this.hb.hb_version_string(); u8[at] !== 0; at++) version += String.fromCharCode(u8[at]!);
    return version;
  }

  /**
   * A face for the font file `bytes` (its first face). The bytes are
   * copied into the heap and freed, with the face, when `owner` (the
   * caller's handle for this face) is collected.
   */
  openFont(bytes: Uint8Array, owner: object): HbFontHandle {
    const hb = this.hb;
    const data = hb.malloc(bytes.byteLength);
    this.u8.set(bytes, data);
    // Read-only: HarfBuzz copies a table it must patch, and never frees
    // the data (no destroy callback); the registry does.
    const blob = hb.hb_blob_create(data, bytes.byteLength, HB_MEMORY_MODE_READONLY, 0, 0);
    const face = hb.hb_face_create(blob, 0);
    hb.hb_blob_destroy(blob);
    const font = hb.hb_font_create(face);
    this.glyphExtents.delete(font);
    const handle = { font, upem: hb.hb_face_get_upem(face) };
    this.faces.register(owner, { data, face, font });
    return handle;
  }

  /**
   * `font` at a point of its design space (`[['wght', 650]]`): a variable
   * font's instance, which shapes, advances and draws as that instance.
   * Freed when `owner` is collected.
   */
  varied(font: HbFontHandle, variations: readonly (readonly [tag: string, value: number])[], owner: object): HbFontHandle {
    const hb = this.hb;
    // A font of its own on the same face, not a sub-font: a sub-font
    // takes its advances from its parent, at the parent's (default)
    // coordinates, so a weight or a width would shape but not advance
    // (#2015).
    const sub = hb.hb_font_create(hb.hb_font_get_face(font.font));
    this.glyphExtents.delete(sub);
    // `hb_variation_t`: a tag and a 32-bit float.
    const ptr = hb.malloc(variations.length * 8);
    const view = new DataView(hb.memory.buffer);
    variations.forEach(([tag, value], i) => {
      view.setUint32(ptr + i * 8, hbTag(tag), true);
      view.setFloat32(ptr + i * 8 + 4, value, true);
    });
    hb.hb_font_set_variations(sub, ptr, variations.length);
    hb.free(ptr);
    this.subFonts.register(owner, sub);
    return { font: sub, upem: font.upem };
  }

  /** Encode `features` into a newly allocated heap array (`hb_feature_t[]`). */
  private writeFeatures(features: readonly (readonly [tag: string, value: number])[]): number {
    const ptr = this.hb.malloc(features.length * FEATURE_BYTES);
    this.syncHeap();
    const words = this.heapU32;
    const off = ptr >>> 2;
    for (let i = 0; i < features.length; i++) {
      const [tag, value] = features[i]!;
      words[off + i * 4] = hbTag(tag);
      words[off + i * 4 + 1] = value >>> 0;
      words[off + i * 4 + 2] = 0;
      words[off + i * 4 + 3] = FEATURE_GLOBAL_END;
    }
    return ptr;
  }

  /** Shape `text` (one bidi run) with `font`. Glyphs in visual order;
   *  clusters are UTF-16 offsets, a letter and its marks one cluster. */
  shape(font: HbFontHandle, text: string, request: HbShapeRequest): HbGlyph[] {
    const hb = this.hb;
    const buf = this.buffer;
    hb.hb_buffer_reset(buf);
    hb.hb_buffer_set_cluster_level(buf, HB_BUFFER_CLUSTER_LEVEL_MONOTONE_GRAPHEMES);
    const textPtr = hb.malloc(text.length * 2 || 2);
    this.syncHeap();
    const u16 = this.heapU16;
    const textOff = textPtr >>> 1;
    for (let i = 0; i < text.length; i++) u16[textOff + i] = text.charCodeAt(i);
    hb.hb_buffer_add_utf16(buf, textPtr, text.length, 0, text.length);
    hb.free(textPtr);
    hb.hb_buffer_guess_segment_properties(buf);
    hb.hb_buffer_set_direction(buf, request.direction === 'rtl' ? HB_DIRECTION_RTL : HB_DIRECTION_LTR);
    if (request.script) {
      const s = this.ascii(request.script);
      hb.hb_buffer_set_script(buf, hb.hb_script_from_string(s, -1));
      hb.free(s);
    }
    if (request.language) {
      const s = this.ascii(request.language);
      hb.hb_buffer_set_language(buf, hb.hb_language_from_string(s, -1));
      hb.free(s);
    }
    const features = request.features ?? [];
    const featuresPtr = features.length > 0 ? this.writeFeatures(features) : 0;
    hb.hb_shape(font.font, buf, featuresPtr, features.length);
    if (featuresPtr) hb.free(featuresPtr);

    const n = hb.hb_buffer_get_length(buf);
    const infos = hb.hb_buffer_get_glyph_infos(buf, 0) >>> 2;
    const positions = hb.hb_buffer_get_glyph_positions(buf, 0) >>> 2;
    this.syncHeap();
    const u32 = this.heapU32;
    const i32 = this.heapI32;
    const glyphs: HbGlyph[] = new Array(n);
    for (let i = 0; i < n; i++) {
      const info = infos + i * GLYPH_WORDS;
      const pos = positions + i * GLYPH_WORDS;
      glyphs[i] = {
        gid: u32[info]!,
        cluster: u32[info + 2]!,
        xAdvance: i32[pos]!,
        yAdvance: i32[pos + 1]!,
        xOffset: i32[pos + 2]!,
        yOffset: i32[pos + 3]!,
      };
    }
    return glyphs;
  }

  // -------------------------------------------------------------------------
  // Measuring (#1942): the advance and the ink of a run, with no glyph list
  // built, for a host that measures text from the font files.
  // -------------------------------------------------------------------------

  /** A heap block reused by every measure: the run's UTF-16 text, then one
   *  `hb_glyph_extents_t`. Grown when a longer text comes. */
  private scratch = 0;
  private scratchBytes = 0;
  private readonly languages = new Map<string, number>();
  private readonly scripts = new Map<string, number>();

  private scratchFor(bytes: number): number {
    if (bytes > this.scratchBytes) {
      if (this.scratch) this.hb.free(this.scratch);
      this.scratchBytes = Math.max(bytes, 2 * this.scratchBytes, 256);
      this.scratch = this.hb.malloc(this.scratchBytes);
    }
    return this.scratch;
  }

  /** HarfBuzz's handle for a BCP 47 tag (interned by HarfBuzz; kept). */
  language(tag: string): number {
    let handle = this.languages.get(tag);
    if (handle === undefined) {
      const s = this.ascii(tag);
      handle = this.hb.hb_language_from_string(s, -1);
      this.hb.free(s);
      this.languages.set(tag, handle);
    }
    return handle;
  }

  /** `features` encoded in the heap, for every {@link measure} that applies
   *  them. Kept for the life of this instance: the caller makes one per
   *  set it uses. */
  featureSet(features: readonly (readonly [tag: string, value: number])[]): HbFeatureSet {
    if (features.length === 0) return { ptr: 0, count: 0 };
    return { ptr: this.writeFeatures(features), count: features.length };
  }

  /** Whether `font` maps the code point `cp` to a glyph of its own. */
  hasGlyph(font: HbFontHandle, cp: number): boolean {
    return this.hb.hb_font_get_nominal_glyph(font.font, cp, this.scratchFor(4)) !== 0;
  }

  /** HarfBuzz's handle for an ISO 15924 script tag (`Latn`); kept. */
  script(tag: string): number {
    let handle = this.scripts.get(tag);
    if (handle === undefined) {
      const s = this.ascii(tag);
      handle = this.hb.hb_script_from_string(s, -1);
      this.hb.free(s);
      this.scripts.set(tag, handle);
    }
    return handle;
  }

  /**
   * Shape `text.slice(o.from, o.to)` left to right with `font`, the rest of
   * `text` as context, and sum its advances, with letter spacing after
   * every glyph cluster but an invisible one and word spacing after every
   * space, as a 2D canvas measures; with `o.ink`, also the box the run's
   * outlines cover. Characters below U+0020 are shaped as spaces, as a
   * canvas measures a tab. Font units throughout.
   */
  measure(font: HbFontHandle, text: string, o: HbMeasureOptions = {}): HbRunMeasure {
    const hb = this.hb;
    const buf = this.buffer;
    const n16 = text.length;
    const from = o.from ?? 0;
    const to = o.to ?? n16;
    // The text, then 16 bytes for one glyph's extents.
    const textPtr = this.scratchFor(n16 * 2 + 20);
    const extentsPtr = (textPtr + n16 * 2 + 3) & ~3;
    this.syncHeap();
    const u16 = this.heapU16;
    const textOff = textPtr >>> 1;
    for (let i = 0; i < n16; i++) {
      const c = text.charCodeAt(i);
      u16[textOff + i] = c < 0x20 ? 0x20 : c;
    }
    hb.hb_buffer_reset(buf);
    // One cluster a character: a mark of its own takes letter spacing, as
    // on a canvas; one that composes with its base does not.
    hb.hb_buffer_set_cluster_level(buf, HB_BUFFER_CLUSTER_LEVEL_MONOTONE_CHARACTERS);
    hb.hb_buffer_add_utf16(buf, textPtr, n16, from, to - from);
    hb.hb_buffer_guess_segment_properties(buf);
    hb.hb_buffer_set_direction(buf, o.rtl === true ? HB_DIRECTION_RTL : HB_DIRECTION_LTR);
    if (o.script) hb.hb_buffer_set_script(buf, o.script);
    if (o.language) hb.hb_buffer_set_language(buf, o.language);
    hb.hb_shape(font.font, buf, o.features?.ptr ?? 0, o.features?.count ?? 0);

    const n = hb.hb_buffer_get_length(buf);
    const positions = hb.hb_buffer_get_glyph_positions(buf, 0) >>> 2;
    const infos = hb.hb_buffer_get_glyph_infos(buf, 0) >>> 2;
    this.syncHeap();
    let i32 = this.heapI32;
    let u32 = this.heapU32;
    const letterSpacing = o.letterSpacing ?? 0;
    const wordSpacing = o.wordSpacing ?? 0;
    const classes = o.classes;
    const ink = o.ink === true;
    const pairKern = o.pairKern;
    const extOff = extentsPtr >>> 2;
    let ec = ink ? this.glyphExtents.get(font.font) : undefined;
    if (ink && ec === undefined) this.glyphExtents.set(font.font, (ec = { seen: new Uint8Array(256), data: new Int32Array(256 * 4) }));
    let lastGid = -1, pen = 0, spacing = 0, clusters = 0, spaces = 0, previous = -1;
    let left = Infinity, right = -Infinity, top = -Infinity, bottom = Infinity;
    for (let i = 0; i < n; i++) {
      const pos = positions + i * GLYPH_WORDS;
      const cluster = u32[infos + i * GLYPH_WORDS + 2]!;
      if (cluster !== previous) {
        // Spacing after the cluster before this one.
        spacing = clusters * letterSpacing + spaces * wordSpacing;
        previous = cluster;
        const cls = classes ? classes[cluster]! : 0;
        if ((cls & HB_CLASS_INVISIBLE) === 0) clusters++;
        if ((cls & HB_CLASS_SPACE) !== 0) spaces++;
      }
      const gid = u32[infos + i * GLYPH_WORDS]!;
      const xAdvance = i32[pos]!;
      if (pairKern && xAdvance !== 0) {
        if (lastGid >= 0) pen += pairKern(lastGid, gid);
        lastGid = gid;
      }
      if (ink) {
        const penI = pen + spacing + i32[pos + 2]!, dyI = i32[pos + 3]!;
        let state = gid < ec!.seen.length ? ec!.seen[gid]! : 0;
        if (state === 0) {
          if (gid >= ec!.seen.length) {
            let cap = ec!.seen.length;
            while (cap <= gid) cap *= 2;
            const seen = new Uint8Array(cap), data = new Int32Array(cap * 4);
            seen.set(ec!.seen);
            data.set(ec!.data);
            ec!.seen = seen;
            ec!.data = data;
          }
          if (hb.hb_font_get_glyph_extents(font.font, gid, extentsPtr)) {
            this.syncHeap();
            i32 = this.heapI32;
            u32 = this.heapU32;
            const w = i32[extOff + 2]!, h = i32[extOff + 3]!;
            if (w === 0 && h === 0) state = 2;
            else {
              const base = gid * 4;
              ec!.data[base] = i32[extOff]!;
              ec!.data[base + 1] = i32[extOff + 1]!;
              ec!.data[base + 2] = w;
              ec!.data[base + 3] = h;
              state = 1;
            }
          } else state = 2;
          ec!.seen[gid] = state;
        }
        if (state === 1) {
          // x_bearing, y_bearing (top), width, height (negative: downwards).
          const base = gid * 4, d = ec!.data;
          const xb = d[base]!, yb = d[base + 1]!;
          left = Math.min(left, penI + xb);
          right = Math.max(right, penI + xb + d[base + 2]!);
          top = Math.max(top, dyI + yb);
          bottom = Math.min(bottom, dyI + yb + d[base + 3]!);
        }
      }
      pen += xAdvance;
    }
    const advance = pen + clusters * letterSpacing + spaces * wordSpacing;
    if (!ink || left === Infinity) return { advance, inkLeft: NaN, inkRight: NaN, inkTop: NaN, inkBottom: NaN };
    return { advance, inkLeft: left, inkRight: right, inkTop: top, inkBottom: bottom };
  }
}

/** The five imports the binary asks for; `heap.memory` is set once the
 *  instance exists. */
function harfBuzzImports(heap: { memory?: WebAssembly.Memory }): WebAssembly.Imports {
  const abort = (what: string) => {
    throw new WebAssembly.RuntimeError(`HarfBuzz aborted (${what})`);
  };
  return {
    env: {
      _abort_js: () => abort('abort'),
      // Emscripten's event loop: nothing here keeps it alive or sets a
      // timer (`alarm`, `setitimer`), and shaping never asks for one.
      _emscripten_runtime_keepalive_clear: () => {},
      _setitimer_js: () => 0,
      // Grow the heap to hold `requested` bytes: double it, as Emscripten
      // does, up to its ceiling. 1 on success, 0 when it cannot.
      emscripten_resize_heap: (requested: number) => {
        const mem = heap.memory!;
        const old = mem.buffer.byteLength;
        requested >>>= 0;
        if (requested > HEAP_MAX) return 0;
        const target = Math.min(HEAP_MAX, Math.max(requested, old * 2));
        try {
          mem.grow(Math.ceil((target - old) / WASM_PAGE));
          return 1;
        } catch {
          try {
            mem.grow(Math.ceil((requested - old) / WASM_PAGE));
            return 1;
          } catch {
            return 0;
          }
        }
      },
    },
    wasi_snapshot_preview1: {
      proc_exit: (code: number) => abort(`exit ${code}`),
    },
  };
}

function started(instance: WebAssembly.Instance, heap: { memory?: WebAssembly.Memory }): HarfBuzz {
  const hb = instance.exports as unknown as HbExports;
  heap.memory = hb.memory;
  hb.__wasm_call_ctors();
  return new HarfBuzz(hb);
}

/** Instantiate HarfBuzz from its binary. */
export async function instantiateHarfBuzz(wasm: BufferSource): Promise<HarfBuzz> {
  // The heap is the module's own export, known once it is instantiated.
  const heap: { memory?: WebAssembly.Memory } = {};
  const { instance } = await WebAssembly.instantiate(wasm, harfBuzzImports(heap));
  return started(instance, heap);
}

/** Instantiate HarfBuzz at once, for a host that may compile a module of
 *  this size on the thread that asks (Node, Bun, a worker; not a page's
 *  main thread). The CLI's measurer starts it on its first measure. */
export function instantiateHarfBuzzSync(wasm: BufferSource): HarfBuzz {
  const heap: { memory?: WebAssembly.Memory } = {};
  const instance = new WebAssembly.Instance(new WebAssembly.Module(wasm), harfBuzzImports(heap));
  return started(instance, heap);
}
