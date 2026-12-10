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
export const HARFBUZZ_VERSION = '1.6.3';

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
    this.hb.hb_font_destroy(f.font);
    this.hb.hb_face_destroy(f.face);
    this.hb.free(f.data);
  });

  constructor(hb: HbExports) {
    this.hb = hb;
    this.buffer = hb.hb_buffer_create();
  }

  /** The heap as bytes. A fresh view each time: growing the memory
   *  detaches the old one. */
  private get u8(): Uint8Array {
    return new Uint8Array(this.hb.memory.buffer);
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
    const handle = { font, upem: hb.hb_face_get_upem(face) };
    this.faces.register(owner, { data, face, font });
    return handle;
  }

  /** Shape `text` (one bidi run) with `font`. Glyphs in visual order;
   *  clusters are UTF-16 offsets, a letter and its marks one cluster. */
  shape(font: HbFontHandle, text: string, request: HbShapeRequest): HbGlyph[] {
    const hb = this.hb;
    const buf = this.buffer;
    hb.hb_buffer_reset(buf);
    hb.hb_buffer_set_cluster_level(buf, HB_BUFFER_CLUSTER_LEVEL_MONOTONE_GRAPHEMES);
    const textPtr = hb.malloc(text.length * 2 || 2);
    const u16 = new Uint16Array(hb.memory.buffer, textPtr, text.length);
    for (let i = 0; i < text.length; i++) u16[i] = text.charCodeAt(i);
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
    let featuresPtr = 0;
    if (features.length > 0) {
      featuresPtr = hb.malloc(features.length * FEATURE_BYTES);
      const words = new Uint32Array(hb.memory.buffer, featuresPtr, features.length * 4);
      features.forEach(([tag, value], i) => {
        words[i * 4] = hbTag(tag);
        words[i * 4 + 1] = value >>> 0;
        words[i * 4 + 2] = 0;
        words[i * 4 + 3] = FEATURE_GLOBAL_END;
      });
    }
    hb.hb_shape(font.font, buf, featuresPtr, features.length);
    if (featuresPtr) hb.free(featuresPtr);

    const n = hb.hb_buffer_get_length(buf);
    const infos = hb.hb_buffer_get_glyph_infos(buf, 0) >>> 2;
    const positions = hb.hb_buffer_get_glyph_positions(buf, 0) >>> 2;
    const u32 = new Uint32Array(hb.memory.buffer);
    const i32 = new Int32Array(hb.memory.buffer);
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
    const ptr = this.hb.malloc(features.length * FEATURE_BYTES);
    const words = new Uint32Array(this.hb.memory.buffer, ptr, features.length * 4);
    features.forEach(([tag, value], i) => {
      words[i * 4] = hbTag(tag);
      words[i * 4 + 1] = value >>> 0;
      words[i * 4 + 2] = 0;
      words[i * 4 + 3] = FEATURE_GLOBAL_END;
    });
    return { ptr, count: features.length };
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
    const u16 = new Uint16Array(hb.memory.buffer, textPtr, n16);
    for (let i = 0; i < n16; i++) {
      const c = text.charCodeAt(i);
      u16[i] = c < 0x20 ? 0x20 : c;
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
    // Ids and pens first: extents calls may grow the heap, detaching views.
    const i32 = new Int32Array(hb.memory.buffer);
    const u32 = new Uint32Array(hb.memory.buffer);
    const letterSpacing = o.letterSpacing ?? 0;
    const wordSpacing = o.wordSpacing ?? 0;
    const classes = o.classes;
    const ink = o.ink === true;
    const pairKern = o.pairKern;
    let lastGid = -1;
    let pen = 0;
    let spacing = 0;
    let clusters = 0;
    let spaces = 0;
    let previous = -1;
    const gids: number[] = ink ? new Array<number>(n) : [];
    const pens: number[] = ink ? new Array<number>(n) : [];
    const dys: number[] = ink ? new Array<number>(n) : [];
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
        gids[i] = gid;
        pens[i] = pen + spacing + i32[pos + 2]!;
        dys[i] = i32[pos + 3]!;
      }
      pen += xAdvance;
    }
    const advance = pen + clusters * letterSpacing + spaces * wordSpacing;
    const out: HbRunMeasure = { advance, inkLeft: NaN, inkRight: NaN, inkTop: NaN, inkBottom: NaN };
    if (!ink) return out;
    let left = Infinity;
    let right = -Infinity;
    let top = -Infinity;
    let bottom = Infinity;
    for (let i = 0; i < n; i++) {
      if (!hb.hb_font_get_glyph_extents(font.font, gids[i]!, extentsPtr)) continue;
      const e = new Int32Array(hb.memory.buffer, extentsPtr, 4);
      // x_bearing, y_bearing (top), width, height (negative: downwards).
      const xb = e[0]!;
      const yb = e[1]!;
      const w = e[2]!;
      const h = e[3]!;
      if (w === 0 && h === 0) continue;
      left = Math.min(left, pens[i]! + xb);
      right = Math.max(right, pens[i]! + xb + w);
      top = Math.max(top, dys[i]! + yb);
      bottom = Math.min(bottom, dys[i]! + yb + h);
    }
    if (left !== Infinity) {
      out.inkLeft = left;
      out.inkRight = right;
      out.inkTop = top;
      out.inkBottom = bottom;
    }
    return out;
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

/** The literal, so a bundler emits the binary beside the chunk. */
function besideThisModule(): URL {
  return new URL('./harfbuzz.wasm', import.meta.url);
}

/** Whether `bytes` start as a WebAssembly module (`\0asm`): a server that
 *  answers a missing file with a page must not reach `instantiate`. */
function isWasm(bytes: Uint8Array): boolean {
  return bytes.length > 8 && bytes[0] === 0 && bytes[1] === 0x61 && bytes[2] === 0x73 && bytes[3] === 0x6d;
}

/** Read a `file:` URL. `node:fs` is named through a variable, so a
 *  bundler or a CDN leaves it alone, and only a host that runs from files
 *  (Node, Deno, Bun) ever imports it. */
async function readFileUrl(url: URL): Promise<Uint8Array> {
  const fsModule = 'node:fs/promises';
  const fs = (await import(/* webpackIgnore: true */ /* turbopackIgnore: true */ /* @vite-ignore */ fsModule)) as {
    readFile(path: URL): Promise<Uint8Array>;
  };
  return new Uint8Array(await fs.readFile(url));
}

async function fetchBytes(url: URL): Promise<Uint8Array> {
  if (url.protocol === 'file:') return readFileUrl(url);
  const response = await fetch(url);
  if (!response.ok) throw new Error(`HTTP ${response.status}`);
  return new Uint8Array(await response.arrayBuffer());
}

/** What a relative `source` resolves against: the page's (or worker's)
 *  location, as a `fetch` would; this module's URL where there is none. */
export function sourceBase(): string {
  return (globalThis as { location?: { href?: string } }).location?.href ?? import.meta.url;
}

/** The places the binary is looked for when the caller gave none. */
function defaultLocations(): URL[] {
  const beside = besideThisModule();
  if (beside.protocol === 'file:') {
    // From `src` (tests) or a `dist` built without the copy: the package
    // this binding is written against. Resolved against `beside`, not
    // `import.meta.url`, so no bundler takes it for an asset to emit.
    return [beside, new URL('../node_modules/harfbuzzjs/dist/harfbuzz.wasm', beside)];
  }
  return [
    beside,
    new URL(`https://cdn.jsdelivr.net/npm/harfbuzzjs@${HARFBUZZ_VERSION}/dist/harfbuzz.wasm`),
    new URL(`https://esm.sh/harfbuzzjs@${HARFBUZZ_VERSION}/dist/harfbuzz.wasm`),
  ];
}

/**
 * Load HarfBuzz from `source`, or from the default locations in turn.
 * Rejects with every place tried and why it failed.
 */
export async function loadHarfBuzz(source?: HarfBuzzWasmSource): Promise<HarfBuzz> {
  if (source !== undefined && typeof source !== 'string' && !(source instanceof URL)) {
    const bytes = ArrayBuffer.isView(source)
      ? new Uint8Array(source.buffer, source.byteOffset, source.byteLength)
      : new Uint8Array(source);
    return instantiateHarfBuzz(bytes as Uint8Array<ArrayBuffer>);
  }
  const locations = source !== undefined ? [new URL(source, sourceBase())] : defaultLocations();
  const failures: string[] = [];
  for (const url of locations) {
    let bytes: Uint8Array;
    try {
      bytes = await fetchBytes(url);
    } catch (err) {
      failures.push(`${url.href}: ${err instanceof Error ? err.message : String(err)}`);
      continue;
    }
    if (!isWasm(bytes)) {
      failures.push(`${url.href}: not a WebAssembly file`);
      continue;
    }
    return instantiateHarfBuzz(bytes as Uint8Array<ArrayBuffer>);
  }
  throw new Error(failures.join('; '));
}
