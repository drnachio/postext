// A variable font set at one point of its design space, written as a
// static font (#2015): HarfBuzz's subsetter (`harfbuzz-subset.wasm`, the
// harfbuzzjs release `harfbuzz.ts` is written for) pins every axis, keeps
// every glyph with its id and every table, and applies the variations to
// the outlines, the advances, the metrics and the kerning. The PDF embeds
// such an instance at each weight and size it sets, so it needs no
// variable-font support from a viewer or a printer; the command line
// draws with it.
//
// The binary is looked for as `harfbuzz.wasm` is (`harfbuzzLoad.ts`):
// beside this module, where the build copies it, then the harfbuzzjs
// package in the source tree, then the same release on two CDNs. It needs
// no imports, so it is instantiated as it is.

import { HARFBUZZ_VERSION, type HarfBuzzWasmSource } from './harfbuzz.js';
import { sourceBase } from './harfbuzzLoad.js';
import { variationAxisRanges } from './fontTables.js';

interface SubsetExports {
  memory: WebAssembly.Memory;
  _initialize?: () => void;
  malloc(size: number): number;
  free(ptr: number): void;
  hb_blob_create(data: number, length: number, mode: number, userData: number, destroy: number): number;
  hb_blob_destroy(blob: number): void;
  hb_blob_get_length(blob: number): number;
  hb_blob_get_data(blob: number, length: number): number;
  hb_face_create(blob: number, index: number): number;
  hb_face_destroy(face: number): void;
  hb_face_reference_blob(face: number): number;
  hb_subset_input_create_or_fail(): number;
  hb_subset_input_destroy(input: number): void;
  hb_subset_input_keep_everything(input: number): void;
  hb_subset_input_pin_axis_location(input: number, face: number, tag: number, value: number): number;
  hb_subset_or_fail(face: number, input: number): number;
}

const HB_MEMORY_MODE_READONLY = 1;

function hbTag(tag: string): number {
  return ((tag.charCodeAt(0) & 0xff) << 24 | (tag.charCodeAt(1) & 0xff) << 16 | (tag.charCodeAt(2) & 0xff) << 8 | (tag.charCodeAt(3) & 0xff)) >>> 0;
}

/** A running HarfBuzz subsetter. */
export class FontInstancer {
  constructor(private readonly hb: SubsetExports) {}

  /**
   * `bytes`, a variable TrueType or OpenType font, as a static font at
   * `axes` (by tag); an axis not named is set at its default, a value
   * outside its range held to it. Null when the subsetter refuses the
   * file. A file with no `fvar` table comes back as it is.
   */
  instance(bytes: Uint8Array, axes: Readonly<Record<string, number>>): Uint8Array | null {
    const ranges = variationAxisRanges(bytes);
    if (ranges.length === 0) return bytes;
    const hb = this.hb;
    const data = hb.malloc(bytes.byteLength);
    if (!data) return null;
    new Uint8Array(hb.memory.buffer).set(bytes, data);
    const blob = hb.hb_blob_create(data, bytes.byteLength, HB_MEMORY_MODE_READONLY, 0, 0);
    const face = hb.hb_face_create(blob, 0);
    const input = hb.hb_subset_input_create_or_fail();
    let out: Uint8Array | null = null;
    try {
      if (!input) return null;
      hb.hb_subset_input_keep_everything(input);
      for (const axis of ranges) {
        const asked = axes[axis.tag];
        const value = typeof asked === 'number' && Number.isFinite(asked) ? Math.min(axis.max, Math.max(axis.min, asked)) : axis.default;
        if (!hb.hb_subset_input_pin_axis_location(input, face, hbTag(axis.tag), value)) return null;
      }
      const result = hb.hb_subset_or_fail(face, input);
      if (!result) return null;
      const resultBlob = hb.hb_face_reference_blob(result);
      const length = hb.hb_blob_get_length(resultBlob);
      const at = hb.hb_blob_get_data(resultBlob, 0);
      out = length > 0 && at ? new Uint8Array(hb.memory.buffer, at, length).slice() : null;
      hb.hb_blob_destroy(resultBlob);
      hb.hb_face_destroy(result);
    } finally {
      if (input) hb.hb_subset_input_destroy(input);
      hb.hb_face_destroy(face);
      hb.hb_blob_destroy(blob);
      hb.free(data);
    }
    return out;
  }
}

/** The places the binary is looked for when the caller gave none. */
function defaultLocations(): URL[] {
  const beside = new URL('./harfbuzz-subset.wasm', import.meta.url);
  if (beside.protocol === 'file:') return [beside, new URL('../../node_modules/harfbuzzjs/dist/harfbuzz-subset.wasm', beside)];
  return [
    beside,
    new URL(`https://cdn.jsdelivr.net/npm/harfbuzzjs@${HARFBUZZ_VERSION}/dist/harfbuzz-subset.wasm`),
    new URL(`https://esm.sh/harfbuzzjs@${HARFBUZZ_VERSION}/dist/harfbuzz-subset.wasm`),
  ];
}

async function readUrl(url: URL): Promise<Uint8Array> {
  if (url.protocol === 'file:') {
    const fsModule = 'node:fs/promises';
    const fs = (await import(/* webpackIgnore: true */ /* turbopackIgnore: true */ /* @vite-ignore */ fsModule)) as { readFile(path: URL): Promise<Uint8Array> };
    return new Uint8Array(await fs.readFile(url));
  }
  const response = await fetch(url);
  if (!response.ok) throw new Error(`HTTP ${response.status}`);
  return new Uint8Array(await response.arrayBuffer());
}

function isWasm(bytes: Uint8Array): boolean {
  return bytes.length > 8 && bytes[0] === 0 && bytes[1] === 0x61 && bytes[2] === 0x73 && bytes[3] === 0x6d;
}

async function instantiate(bytes: Uint8Array): Promise<FontInstancer> {
  const { instance } = await WebAssembly.instantiate(bytes as Uint8Array<ArrayBuffer>, {});
  const hb = instance.exports as unknown as SubsetExports;
  hb._initialize?.();
  return new FontInstancer(hb);
}

let loading: Promise<FontInstancer> | undefined;

/**
 * Load HarfBuzz's subsetter from `source` (its URL or bytes), or from the
 * default locations in turn; once a thread. Rejects with every place tried.
 */
export function loadFontInstancer(source?: HarfBuzzWasmSource): Promise<FontInstancer> {
  if (source === undefined && loading) return loading;
  const run = (async () => {
    if (source !== undefined && typeof source !== 'string' && !(source instanceof URL)) {
      const bytes = ArrayBuffer.isView(source) ? new Uint8Array(source.buffer, source.byteOffset, source.byteLength) : new Uint8Array(source);
      return instantiate(bytes);
    }
    const locations = source !== undefined ? [new URL(source, sourceBase())] : defaultLocations();
    const failures: string[] = [];
    for (const url of locations) {
      try {
        const bytes = await readUrl(url);
        if (isWasm(bytes)) return await instantiate(bytes);
        failures.push(`${url.href}: not a WebAssembly file`);
      } catch (err) {
        failures.push(`${url.href}: ${err instanceof Error ? err.message : String(err)}`);
      }
    }
    throw new Error(failures.join('; '));
  })();
  if (source === undefined) {
    loading = run;
    run.catch(() => {
      if (loading === run) loading = undefined;
    });
  }
  return run;
}
