/**
 * Bit-exact parity & determinism suite across `postext-wasm`, `postext-native`
 * (1 thread), and `postext-native` (Rayon multi-thread) (#2409).
 *
 * When no native `.node` addon is built on disk (e.g. default CI runners),
 * verifies clean silent fallback to `postext-wasm` and skips native-only
 * parity assertions cleanly.
 */
import { afterAll, describe, expect, it } from 'vitest';
import {
  activeEngineKind,
  getNativeBatchExports,
  setEnginePreference,
  setNativeThreads,
} from '../../knuthPlass/wasm/engine.js';
import { computeBreakpoints } from '../../knuthPlass/breakpoints.js';
import type { KPItem, KPOptions } from '../../knuthPlass/types.js';
import { resolveParagraph } from '../../writing/bidi/paragraph.js';
import { deflateSync, inflateSync, unzipSync, unzlibSync, zipSync, zlibSync } from '../../util/compress.js';
import { proofRgbaLut, separateRgbaLut } from '../../color/wasmLut.js';
import type { RgbLut } from '../../color/transform.js';
import { parseMarkdownWithIssues } from '../../parse/blockParser.js';
import { decodeNativeParsedChapter } from '../../parse/wasm/index.js';
import { OPT_FENCES, OPT_GFM } from '../../parse/wasm/abi.js';
import {
  balanceColumnHeightWasm,
  chooseParagraphSplitWasm,
  vdtDeltaDecodeI32Wasm,
  vdtDeltaEncodeI32Wasm,
  vdtHash64Wasm,
} from '../../pipeline/build/wasmLayout.js';
import { buildBundle } from '../../bundle/book.js';

class StubCtx {
  font = '';
  measureText(s: string): { width: number } {
    return { width: s.length * 7 };
  }
}
if (typeof (globalThis as { OffscreenCanvas?: unknown }).OffscreenCanvas === 'undefined') {
  (globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
    getContext(): StubCtx {
      return new StubCtx();
    }
  };
}

function makeLut(size: number, channels: 3 | 4): RgbLut {
  const data = new Float32Array(size * size * size * channels);
  for (let r = 0; r < size; r++) {
    for (let g = 0; g < size; g++) {
      for (let b = 0; b < size; b++) {
        const idx = ((r * size + g) * size + b) * channels;
        const rf = r / (size - 1);
        const gf = g / (size - 1);
        const bf = b / (size - 1);
        if (channels === 4) {
          const k = 1 - Math.max(rf, gf, bf);
          data[idx] = Math.max(0, 1 - rf - k);
          data[idx + 1] = Math.max(0, 1 - gf - k);
          data[idx + 2] = Math.max(0, 1 - bf - k);
          data[idx + 3] = k;
        } else {
          data[idx] = rf * 0.9 + 0.05;
          data[idx + 1] = gf * 0.85 + 0.05;
          data[idx + 2] = bf * 0.95;
        }
      }
    }
  }
  return { size, channels, data };
}

function sampleKpItems(): KPItem[] {
  const items: KPItem[] = [];
  for (let i = 0; i < 60; i++) {
    items.push({ type: 'box', width: 22 + ((i * 13) % 35), chars: 4 + (i % 6), sourceIndex: i * 2 });
    if (i < 59) {
      items.push({ type: 'glue', width: 4, stretch: 2, shrink: 1.33, sourceIndex: i * 2 + 1 });
    }
  }
  items.push({ type: 'glue', width: 0, stretch: 1e7, shrink: 0, sourceIndex: -1 });
  items.push({ type: 'penalty', width: 0, penalty: -1e7, flagged: false, sourceIndex: -1 });
  return items;
}

const sampleChapters = Array.from({ length: 16 }, (_, i) => [
  `# Chapter ${i + 1} {id="ch-${i + 1}"}`,
  '',
  `In chapter ${i + 1}, we typeset **bold**, *italic*, and plain paragraphs across multiple lines to verify 100% deterministic parity.`,
  '',
  ':::verse{style="verse"}',
  `First hemistich ${i + 1} || Second hemistich ${i + 1}`,
  ':::',
  '',
  `{私|わたくし}の章 ${i + 1}。{頭文字|かしらもじ}。`,
].join('\n'));

setEnginePreference('auto');
const hasNative = activeEngineKind() === 'native';

afterAll(() => {
  setEnginePreference('auto');
  if (hasNative) setNativeThreads(0);
});

describe('native vs wasm engine parity (#2409)', () => {
  it('selects wasm cleanly when preference is wasm', () => {
    setEnginePreference('wasm');
    expect(activeEngineKind()).toBe('wasm');
    expect(getNativeBatchExports()).toBeNull();
  });

  it.skipIf(!hasNative)('matches bit-for-bit across wasm, native (1T), and native (8T) on all core kernels', () => {
    const items = sampleKpItems();
    const kpOpts: KPOptions = {
      lineWidth: () => 280,
      lineWidthUniformFrom: 0,
      normalSpaceWidth: 4,
      maxStretchRatio: 3,
      minShrinkRatio: 0.67,
      consecutiveHyphenDemerit: 3000,
      fitnessClassDemerit: 100,
    };
    const bidiSample = 'Hello مرحبا 123 عالم (test) نهاية!';
    const payload = new TextEncoder().encode('postext native vs wasm parity check '.repeat(120));
    const zipInput = { 'a.txt': payload, 'dir/b.txt': payload.slice(0, 200) };
    const deltas = [10, 12, 15, 14, 100, 99, 99, 105, -20, 0, 42];

    const runCore = () => {
      const kp = computeBreakpoints(items, kpOpts);
      const bidi = resolveParagraph(bidiSample, 'auto');
      const defl = deflateSync(payload, { level: 6 });
      const infl = inflateSync(defl);
      const z = zlibSync(payload, { level: 6 });
      const uz = unzlibSync(z);
      // Crossing a two-second DOS timestamp boundary must not change the test input.
      const archive = zipSync(zipInput, { mtime: new Date(1980, 0, 1) });
      const unzipped = unzipSync(archive);
      const split = chooseParagraphSplitWasm(7, 4, {
        avoidOrphans: true,
        orphanMinLines: 2,
        orphanPenalty: 100,
        avoidWidows: true,
        widowMinLines: 2,
        widowPenalty: 100,
        slackWeight: 1,
      });
      const bal = balanceColumnHeightWasm([12, 12, 24, 12, 18, 12, 24, 12], 2, 12, 200);
      const h64 = vdtHash64Wasm(payload);
      const enc = vdtDeltaEncodeI32Wasm(deltas)!;
      const dec = vdtDeltaDecodeI32Wasm(enc, deltas.length);
      const parsed = sampleChapters.map((md) => parseMarkdownWithIssues(md, { gfm: true }));
      return {
        kp,
        bidiLevels: Array.from(bidi.levels),
        bidiPar: bidi.paragraphLevel,
        defl: Array.from(defl),
        infl: Array.from(infl),
        z: Array.from(z),
        uz: Array.from(uz),
        archive: Array.from(archive),
        unzipA: Array.from(unzipped['a.txt']!),
        split,
        bal,
        h64,
        enc: Array.from(enc),
        dec,
        parsedJson: JSON.stringify(parsed),
      };
    };

    setEnginePreference('wasm');
    expect(activeEngineKind()).toBe('wasm');
    const wasmRes = runCore();

    setEnginePreference('native');
    expect(activeEngineKind()).toBe('native');
    expect(setNativeThreads(1)).toBe(1);
    const nat1Res = runCore();

    expect(setNativeThreads(8)).toBe(8);
    const nat8Res = runCore();

    expect(nat1Res).toEqual(wasmRes);
    expect(nat8Res).toEqual(wasmRes);
  });

  it.skipIf(!hasNative)('matches bit-for-bit on Rayon parallel 3D LUT CMYK separation and soft-proofing', () => {
    const lut4 = makeLut(9, 4);
    const lut3 = makeLut(9, 3);
    const pixels = 65_536;
    const rgba = new Uint8Array(pixels * 4);
    for (let i = 0; i < pixels; i++) {
      rgba[i * 4] = (i * 37) & 255;
      rgba[i * 4 + 1] = (i * 73) & 255;
      rgba[i * 4 + 2] = (i * 113) & 255;
      rgba[i * 4 + 3] = i % 19 === 0 ? 128 : 255;
    }

    setEnginePreference('wasm');
    const wasmSep = separateRgbaLut(lut4, rgba, false);
    const wasmFlat = separateRgbaLut(lut4, rgba, true);
    const wasmProof = proofRgbaLut(lut3, rgba);

    setEnginePreference('native');
    setNativeThreads(1);
    const nat1Sep = separateRgbaLut(lut4, rgba, false);
    const nat1Flat = separateRgbaLut(lut4, rgba, true);
    const nat1Proof = proofRgbaLut(lut3, rgba);

    setNativeThreads(8);
    const nat8Sep = separateRgbaLut(lut4, rgba, false);
    const nat8Flat = separateRgbaLut(lut4, rgba, true);
    const nat8Proof = proofRgbaLut(lut3, rgba);

    expect(nat1Sep.cmyk).toEqual(wasmSep.cmyk);
    expect(nat1Sep.alpha).toEqual(wasmSep.alpha);
    expect(nat8Sep.cmyk).toEqual(wasmSep.cmyk);
    expect(nat8Sep.alpha).toEqual(wasmSep.alpha);

    expect(nat1Flat.cmyk).toEqual(wasmFlat.cmyk);
    expect(nat8Flat.cmyk).toEqual(wasmFlat.cmyk);

    expect(nat1Proof).toEqual(wasmProof);
    expect(nat8Proof).toEqual(wasmProof);
  });

  it.skipIf(!hasNative)('matches bit-for-bit on Rayon batch chapter parsing, glyph-fallback scan, and buildBundle', () => {
    setEnginePreference('native');
    const batch = getNativeBatchExports()!;
    const flags = new Uint32Array(sampleChapters.length).fill(OPT_FENCES | OPT_GFM);
    const raw1 = batch.prs_parse_chapters_batch(sampleChapters, flags, 1);
    const raw8 = batch.prs_parse_chapters_batch(sampleChapters, flags, 8);
    expect(raw1.length).toBe(sampleChapters.length);
    for (let i = 0; i < sampleChapters.length; i++) {
      const a = decodeNativeParsedChapter(sampleChapters[i]!, { gfm: true }, raw1[i]!);
      const b = decodeNativeParsedChapter(sampleChapters[i]!, { gfm: true }, raw8[i]!);
      expect(a).toEqual(b);
    }

    // Glyph fallback Rayon batch scan determinism
    const covAscii = new Uint32Array([0x0020, 0x007e]);
    const covLatin = new Uint32Array([0x0020, 0x00ff]);
    const texts = Array.from({ length: 12 }, (_, i) => {
      const s = `Sample ${i} café мир 世界 𐐷`;
      const u16 = new Uint16Array(s.length);
      for (let k = 0; k < s.length; k++) u16[k] = s.charCodeAt(k);
      return u16;
    });
    const slotCovs = new Uint32Array(texts.map((_, i) => i % 2));
    const gf1 = batch.meas_gf_scan_batch([covAscii, covLatin], texts, slotCovs, 1);
    const gf8 = batch.meas_gf_scan_batch([covAscii, covLatin], texts, slotCovs, 8);
    expect(gf8).toEqual(gf1);

    // Full buildBundle multi-chapter VDT parity: wasm vs native 1T vs native 8T
    const bundle = {
      chapters: sampleChapters.slice(0, 6).map((markdown) => ({ markdown })),
      config: {},
    };

    setEnginePreference('wasm');
    const docsWasm = JSON.stringify(buildBundle(bundle));

    setEnginePreference('native');
    setNativeThreads(1);
    const docsNat1 = JSON.stringify(buildBundle(bundle));

    setNativeThreads(8);
    const docsNat8 = JSON.stringify(buildBundle(bundle));

    expect(docsNat1).toBe(docsWasm);
    expect(docsNat8).toBe(docsWasm);
  });
});
