// Batch glyph-fallback coverage scan over `postext-wasm` (`rust/crates/measure`, #2406).
// Pre-compiles each registered face's coverage + Unicode SKIPPED ranges into an
// 8 KB L1-resident BMP bitset in WASM linear memory and streams document text
// chunks without allocating per-character JS strings or Sets.

import type { VDTBlock, VDTDocument } from '../vdt.js';
import { standsAsMade } from '../pipeline/build/passMade.js';
import { readyWasmInstance } from '../knuthPlass/wasm/engine.js';
import { fontStringFamilies, parseFontString, type FontFaceRequest } from '../measure/fontString.js';
import { faceRequestKey, GLYPH_PROBE_FAMILY, isGenericFamily } from './faces.js';
import type { CodePointRanges } from './cmap.js';
import {
  GLYPH_FALLBACK_LISTED,
  symbolFontHas,
  type Add,
  type DocumentTexts,
  type GlyphFallback,
  type HasGlyph,
} from './glyphFallback.js';

interface GfWasmExports {
  memory: WebAssembly.Memory;
  meas_u16_buf(len: number): number;
  meas_u32_buf(len: number): number;
  meas_gf_clear_coverages(): void;
  meas_gf_register_coverage(pairCount: number): number;
  meas_gf_reset_session(): void;
  meas_gf_add_slot(covId: number): number;
  meas_gf_feed_u16(slotId: number, len: number): void;
  meas_gf_missing_len(slotId: number): number;
  meas_gf_missing_ptr(slotId: number): number;
}

function getGfExports(): GfWasmExports | null {
  const inst = readyWasmInstance();
  if (!inst) return null;
  const exp = inst.exports as Partial<GfWasmExports>;
  return typeof exp.meas_gf_feed_u16 === 'function' ? (exp as GfWasmExports) : null;
}

const CHUNK_U16 = 32768;
const EMPTY_MISSING: readonly string[] = [];

let boundExports: GfWasmExports | null = null;
let syncedEpoch = -1;
const covIdByFace = new Map<string, number>();

let heapBuf: ArrayBuffer | null = null;
let heapU16!: Uint16Array;
let heapU32!: Uint32Array;
let u16Ptr = 0;

function syncViews(exp: GfWasmExports): void {
  const buf = exp.memory.buffer;
  if (buf === heapBuf) return;
  heapBuf = buf;
  heapU16 = new Uint16Array(buf);
  heapU32 = new Uint32Array(buf);
}

function ensureCoverageId(
  exp: GfWasmExports,
  faceKey: string,
  face: FontFaceRequest,
  lookupRanges: (family: string, weight: number, style: 'normal' | 'italic') => CodePointRanges | null,
): number {
  const hit = covIdByFace.get(faceKey);
  if (hit !== undefined) return hit;
  const ranges = lookupRanges(face.family, face.weight, face.style);
  if (!ranges) {
    covIdByFace.set(faceKey, 0);
    return 0;
  }
  const pairs = ranges.length;
  const ptr = exp.meas_u32_buf(pairs * 2);
  syncViews(exp);
  const off = ptr >>> 2;
  const u32 = heapU32;
  for (let i = 0; i < pairs; i++) {
    const r = ranges[i]!;
    u32[off + i * 2] = r[0];
    u32[off + i * 2 + 1] = r[1];
  }
  const id = exp.meas_gf_register_coverage(pairs);
  covIdByFace.set(faceKey, id);
  return id;
}

const keptReadings = new WeakMap<object, (string | undefined)[]>();

function keptTexts<T extends object>(value: T, read: (value: T, add: Add) => void): (string | undefined)[] {
  const made = standsAsMade(value);
  if (made) {
    const kept = keptReadings.get(value);
    if (kept) return kept;
  }
  const texts: (string | undefined)[] = [];
  read(value, (font, text) => {
    texts.push(font, text);
  });
  if (made) keptReadings.set(value, texts);
  return texts;
}

export function walkDocumentTexts(
  doc: VDTDocument,
  readBlock: (block: VDTBlock, add: Add) => void,
  walkNode: (node: unknown, add: Add) => void,
  add: Add,
): void {
  const blocks = new Set(doc.blocks);
  for (const page of doc.pages) {
    if (page.floats) for (const b of page.floats) blocks.add(b);
    if (page.marginNotes) for (const b of page.marginNotes) blocks.add(b);
  }
  for (const block of blocks) {
    if (standsAsMade(block)) {
      const texts = keptTexts(block, readBlock);
      for (let i = 0; i < texts.length; i += 2) add(texts[i], texts[i + 1]);
    } else {
      readBlock(block, add);
    }
  }
  for (const page of doc.pages) {
    if (standsAsMade(page)) {
      const texts = keptTexts(page, walkNode);
      for (let i = 0; i < texts.length; i += 2) add(texts[i], texts[i + 1]);
    } else {
      walkNode(page, add);
    }
  }
}

export interface WasmGlyphFallbackScan {
  fallbacks: GlyphFallback[];
  anyMissing: boolean;
  reading: DocumentTexts;
}

/**
 * Scans `doc` against registered font coverage in Rust/WASM.
 * Returns `null` when WASM is unavailable so the caller falls back to TS.
 */
export function scanGlyphFallbacksWasm(
  doc: VDTDocument,
  epoch: number,
  walkDoc: (doc: VDTDocument, add: Add) => void,
  lookupRanges: (family: string, weight: number, style: 'normal' | 'italic') => CodePointRanges | null,
  hasGlyph: HasGlyph,
  skip?: ReadonlySet<string>,
  symbolFont?: string,
): WasmGlyphFallbackScan | null {
  const exp = getGfExports();
  if (!exp) return null;

  if (boundExports !== exp || syncedEpoch !== epoch) {
    boundExports = exp;
    syncedEpoch = epoch;
    covIdByFace.clear();
    heapBuf = null;
    u16Ptr = 0;
    exp.meas_gf_clear_coverages();
  }

  exp.meas_gf_reset_session();
  u16Ptr = exp.meas_u16_buf(CHUNK_U16);
  syncViews(exp);

  interface SlotInfo {
    font: string;
    face: FontFaceRequest;
    key: string;
    slot: number;
  }
  const fontToSlot = new Map<string, number>();
  const slots: SlotInfo[] = [];

  let curFont: string | undefined;
  let curSlot = -1;
  let u16Off = u16Ptr >>> 1;
  let bufPos = 0;

  const flush = (): void => {
    if (bufPos > 0 && curSlot >= 0) {
      exp.meas_gf_feed_u16(curSlot, bufPos);
      bufPos = 0;
    }
  };

  const add: Add = (font, text) => {
    if (!font || !text) return;
    if (font !== curFont) {
      flush();
      let slot = fontToSlot.get(font);
      if (slot === undefined) {
        const face = parseFontString(font);
        if (!face || isGenericFamily(face.family) || face.family === GLYPH_PROBE_FAMILY) {
          slot = -1;
        } else {
          const key = faceRequestKey(face);
          if (skip?.has(key)) {
            slot = -1;
          } else {
            const covId = ensureCoverageId(exp, key, face, lookupRanges);
            if (covId === 0) {
              slot = -1;
            } else {
              slot = exp.meas_gf_add_slot(covId);
              slots.push({ font, face, key, slot });
              // Re-acquire staging pointer in case register_coverage grew memory.
              u16Ptr = exp.meas_u16_buf(CHUNK_U16);
              syncViews(exp);
              u16Off = u16Ptr >>> 1;
            }
          }
        }
        fontToSlot.set(font, slot);
      }
      curFont = font;
      curSlot = slot;
    }
    if (curSlot < 0) return;

    const len = text.length;
    const u16 = heapU16;
    if (bufPos + len < CHUNK_U16) {
      const dst = u16Off + bufPos;
      for (let i = 0; i < len; i++) u16[dst + i] = text.charCodeAt(i);
      bufPos += len;
      return;
    }
    let src = 0;
    while (src < len) {
      let avail = CHUNK_U16 - bufPos;
      if (avail < 2 && len - src >= 2) {
        exp.meas_gf_feed_u16(curSlot, bufPos);
        bufPos = 0;
        avail = CHUNK_U16;
      }
      let take = len - src <= avail ? len - src : avail;
      if (src + take < len) {
        const last = text.charCodeAt(src + take - 1);
        if (last >= 0xd800 && last <= 0xdbff && take > 1) take--;
      }
      const dst = u16Off + bufPos;
      for (let i = 0; i < take; i++) {
        u16[dst + i] = text.charCodeAt(src + i);
      }
      bufPos += take;
      src += take;
      if (bufPos >= CHUNK_U16 - 1) {
        exp.meas_gf_feed_u16(curSlot, bufPos);
        bufPos = 0;
      }
    }
  };

  walkDoc(doc, add);
  flush();

  interface Found {
    face: FontFaceRequest;
    chars: string[];
    seen: Set<string>;
    suppliers: Set<string>;
  }
  const found = new Map<string, Found>();
  const order: string[] = [];
  const missingByFont = new Map<string, readonly string[]>();
  const charsByFont = new Map<string, Set<string>>();
  let anyMissing = false;

  syncViews(exp);
  for (let i = 0; i < slots.length; i++) {
    const info = slots[i]!;
    const count = exp.meas_gf_missing_len(info.slot);
    if (count === 0) {
      missingByFont.set(info.font, EMPTY_MISSING);
      charsByFont.set(info.font, new Set());
      continue;
    }
    anyMissing = true;
    const ptr = exp.meas_gf_missing_ptr(info.slot);
    syncViews(exp);
    const off = ptr >>> 2;
    const missingChars: string[] = new Array(count);
    const charSet = new Set<string>();
    const rest = fontStringFamilies(info.font).slice(1).filter((f) => f.toLowerCase() !== info.face.family.toLowerCase());
    let entry = found.get(info.key);
    for (let k = 0; k < count; k++) {
      const ch = String.fromCodePoint(heapU32[off + k]!);
      missingChars[k] = ch;
      charSet.add(ch);
      if (entry?.seen.has(ch)) continue;
      if (symbolFontHas(hasGlyph, symbolFont, info.face.weight, info.face.style, ch)) continue;
      if (!entry) {
        found.set(info.key, (entry = { face: info.face, chars: [], seen: new Set(), suppliers: new Set() }));
        order.push(info.key);
      }
      entry.seen.add(ch);
      entry.chars.push(ch);
      entry.suppliers.add(rest.find((f) => hasGlyph(f, info.face.weight, info.face.style, ch) === true) ?? '');
    }
    missingByFont.set(info.font, missingChars);
    charsByFont.set(info.font, charSet);
  }

  const fallbacks: GlyphFallback[] = order.map((key) => {
    const e = found.get(key)!;
    const only = e.suppliers.size === 1 ? [...e.suppliers][0] : '';
    return {
      family: e.face.family,
      weight: e.face.weight,
      style: e.face.style,
      characters: e.chars.slice(0, GLYPH_FALLBACK_LISTED),
      count: e.chars.length,
      ...(only ? { supplier: only } : {}),
    };
  });

  return {
    fallbacks,
    anyMissing,
    reading: {
      chars: charsByFont,
      texts: new Map(),
      complete: true,
      missingByFont,
      missingEpoch: epoch,
    },
  };
}
