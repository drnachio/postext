import { describe, it, expect } from 'vitest';
// @ts-expect-error -- Node's real Buffer is needed here, while the browser package omits @types/node.
import { Buffer } from 'node:buffer';
import { buildDocument } from '../../pipeline/index.js';
import {
  encodeCompactVdt,
  decodeCompactVdt,
  decodeCompactValue,
  verifyCompactVdt,
  inspectCompactVdt,
} from '../../vdt/compact.js';
import { nativeDocument } from '../../vdt/native.js';
import { renderToHtml } from '../../html-backend/render.js';
import { createLayoutWorker } from '../../worker/client.js';
import type { ResponseMessage } from '../../worker/protocol.js';
import type { VDTDocument } from '../../vdt.js';
import {
  BLK_FLAG_AVOID_ORPHANS,
  BLK_FLAG_AVOID_WIDOWS,
  BLK_FLAG_CAN_SPLIT,
  BLOCK_F64_STRIDE,
  BLOCK_U32_STRIDE,
  balanceColumnHeightWasm,
  chooseParagraphSplitWasm,
  noteRowsWasm,
  orientMirroredLinesBatchWasm,
  paginateFlowRunWasm,
  vdtDeltaDecodeI32Wasm,
  vdtDeltaEncodeI32Wasm,
  vdtHash64Wasm,
  vdtVerifyFrameWasm,
} from '../../pipeline/build/wasmLayout.js';
import { initLineBreaker } from '../../knuthPlass/wasm/engine.js';

// Deterministic canvas measurer stub for Node test environment.
class StubCtx {
  font = '';
  measureText(s: string): { width: number } {
    return { width: s.length * 7 };
  }
}
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): StubCtx {
    return new StubCtx();
  }
};

describe('compact VDT codec (PVDT v1)', () => {
  it('roundtrips a multi-page rich Latin document with 100% lossless equality', () => {
    const paragraphs = Array.from({ length: 60 }, (_, i) =>
      `Paragraph **${i + 1}** with *italic* text and a [link](https://example.com/${i}) plus enough words to wrap across multiple lines and multiple pages in a standard book layout.`,
    ).join('\n\n');
    const doc = buildDocument({
      markdown: `# Chapter One\n\n${paragraphs}\n\n- First list item\n- Second list item\n\n## Section 1.1\n\nClosing remarks with a footnote[^n1].\n\n[^n1]: Footnote body text.`,
    });
    expect(doc.pages.length).toBeGreaterThan(1);

    const bytes = encodeCompactVdt(doc);
    expect(bytes).toBeInstanceOf(Uint8Array);
    expect(bytes.buffer).toBeInstanceOf(ArrayBuffer);
    expect(verifyCompactVdt(bytes)).toBe(true);

    const info = inspectCompactVdt(bytes);
    expect(info.valid).toBe(true);
    expect(info.version).toBe(1);
    expect(info.stringCount).toBeGreaterThan(20);
    expect(info.f64Count).toBeGreaterThan(20);
    expect(info.deltaIntCount).toBeGreaterThan(100);

    // Compact binary is substantially smaller than JSON text.
    const jsonBytes = new TextEncoder().encode(JSON.stringify(doc)).byteLength;
    expect(bytes.byteLength).toBeLessThan(jsonBytes * 0.65);

    const decoded = decodeCompactVdt(bytes);
    expect(decoded).toEqual(doc);
  });

  it('roundtrips RTL Arabic prose and verse documents losslessly', () => {
    const doc = buildDocument(
      {
        markdown: [
          '# حكاية التاجر مع العفريت',
          '',
          'بلغني أيها الملك السعيد ذو الرأي الرشيد أن تاجراً من التجار كان كثير المال والمعاملات في البلاد.',
          '',
          ':::verse',
          'أَشْرَقَتْ فِي الدُّجَى فَلَاحَ النَّهَارُ || وَاسْتَنَارَتْ بِنُورِهَا الْأَشْجَارُ',
          'مِنْ سَنَاهَا الشُّمُوسُ تُشْرِقُ لَمَّا || تَتَبَدَّى وَتَنْجَلِي الْأَقْمَارُ',
          ':::',
        ].join('\n'),
      },
      { direction: 'rtl', locale: 'ar' },
    );

    const bytes = encodeCompactVdt(doc);
    expect(verifyCompactVdt(bytes)).toBe(true);
    expect(decodeCompactVdt(bytes)).toEqual(doc);
  });

  it('roundtrips CJK vertical-rl Japanese documents with ruby furigana losslessly', () => {
    const doc = buildDocument(
      {
        markdown: [
          '# 第一章',
          '',
          '{私|わたくし}はその人を常に先生と呼んでいた。だからここでもただ先生と書くだけで本名は打ち明けない。',
          '',
          'これは世間を憚かる遠慮というよりも、その方が私にとって自然だからである。',
        ].join('\n'),
      },
      {
        locale: 'ja',
        layout: { writingMode: 'vertical-rl' },
      },
    );

    const bytes = encodeCompactVdt(doc);
    expect(verifyCompactVdt(bytes)).toBe(true);
    expect(decodeCompactVdt(bytes)).toEqual(doc);
  });

  it('roundtrips documents with math, callouts, and tables losslessly', () => {
    const doc = buildDocument(
      {
        markdown: [
          '# Physics Notes',
          '',
          'Inline energy $E = mc^2$ and display formula:',
          '',
          '$$F = G \\frac{m_1 m_2}{r^2}$$',
          '',
          ':::callout{title="Key Law"}',
          'Force scales inversely with squared distance.',
          ':::',
          '',
          '| Quantity | Symbol | Unit |',
          '| --- | --- | --- |',
          '| Force | F | N |',
          '| Mass | m | kg |',
        ].join('\n'),
      },
      { math: { enabled: true } },
    );

    const bytes = encodeCompactVdt(doc);
    expect(verifyCompactVdt(bytes)).toBe(true);
    expect(decodeCompactVdt(bytes)).toEqual(doc);
  });

  it('detects corrupted frames and rejects invalid headers or checksums', () => {
    const doc = buildDocument({ markdown: '# Integrity\n\nCheck every bit.' });
    const bytes = encodeCompactVdt(doc);
    expect(verifyCompactVdt(bytes)).toBe(true);

    // Flip a payload byte
    const corruptPayload = bytes.slice();
    corruptPayload[corruptPayload.length - 1]! ^= 0x01;
    expect(verifyCompactVdt(corruptPayload)).toBe(false);
    expect(() => decodeCompactVdt(corruptPayload)).toThrow(/checksum|invalid/i);

    // Corrupt magic
    const badMagic = bytes.slice();
    badMagic[0] = 0x00;
    expect(verifyCompactVdt(badMagic)).toBe(false);

    // Truncated buffer
    expect(verifyCompactVdt(bytes.subarray(0, 10))).toBe(false);
  });

  it('preserves edge numeric values and Uint8Array payloads', () => {
    const base = buildDocument({ markdown: 'Edge test.' });
    const extended = {
      ...base,
      _edge: {
        negZero: -0,
        nanVal: Number.NaN,
        inf: Number.POSITIVE_INFINITY,
        ninf: Number.NEGATIVE_INFINITY,
        undefVal: undefined,
        nullVal: null,
        raw: new Uint8Array([0, 1, 127, 128, 255]),
        denseInts: [10, 12, 14, 14, 100, -50, 0, 999999],
      },
    } as unknown as VDTDocument;
    const decoded = decodeCompactVdt(encodeCompactVdt(extended)) as unknown as {
      _edge: {
        negZero: number;
        nanVal: number;
        inf: number;
        ninf: number;
        undefVal: unknown;
        nullVal: unknown;
        raw: Uint8Array;
        denseInts: number[];
      };
    };
    expect(Object.is(decoded._edge.negZero, -0)).toBe(true);
    expect(Number.isNaN(decoded._edge.nanVal)).toBe(true);
    expect(decoded._edge.inf).toBe(Number.POSITIVE_INFINITY);
    expect(decoded._edge.ninf).toBe(Number.NEGATIVE_INFINITY);
    expect('undefVal' in decoded._edge).toBe(true);
    expect(decoded._edge.undefVal).toBeUndefined();
    expect(decoded._edge.nullVal).toBeNull();
    expect(Array.from(decoded._edge.raw)).toEqual([0, 1, 127, 128, 255]);
    expect(decoded._edge.denseInts).toEqual([10, 12, 14, 14, 100, -50, 0, 999999]);
  });

  it('keeps an authored U+FEFF at the start of a string or a key', () => {
    const doc = { ...buildDocument({ markdown: 'Title.' }), '\ufeffheading': '\ufeffTitle' };
    const frame = encodeCompactVdt(doc);
    const result = decodeCompactVdt(frame);
    expect(result).toEqual(doc);
    expect(encodeCompactVdt(result)).toEqual(frame);
  });

  it('returns a regular object with each enumerable key as an own data property', () => {
    const doc = { ...buildDocument({ markdown: 'Keys.' }), ['__proto__']: 'an ordinary property' };
    const result = decodeCompactVdt(encodeCompactVdt(doc));
    expect(Object.getPrototypeOf(result)).toBe(Object.prototype);
    expect(Object.getOwnPropertyDescriptor(result, '__proto__')).toEqual({
      value: 'an ordinary property', enumerable: true, writable: true, configurable: true,
    });
  });

  it('keeps byte fields independent of a frame supplied as a Node Buffer window', () => {
    const doc = { ...buildDocument({ markdown: 'Bytes.' }), bytes: new Uint8Array([0, 7, 255]) };
    const encoded = encodeCompactVdt(doc);
    const storage = Buffer.alloc(encoded.length + 13);
    storage.set(encoded, 9);
    const frame = storage.subarray(9, 9 + encoded.length);
    const result = decodeCompactVdt(frame) as typeof doc;
    expect(result.bytes.constructor).toBe(Uint8Array);
    expect(result.bytes).toEqual(doc.bytes);
    result.bytes[0] = 100;
    expect(verifyCompactVdt(frame)).toBe(true);
    expect(new Uint8Array(frame)).toEqual(encoded);
  });

  it('decodes compactVdt ArrayBuffer transparently in LayoutWorker client', async () => {
    const doc = buildDocument({ markdown: '# Worker Transfer\n\nZero-copy binary VDT test.' });
    const bytes = encodeCompactVdt(doc);

    class StubWorker {
      listeners = new Map<string, ((event: unknown) => void)[]>();
      sent: unknown[] = [];
      addEventListener(type: string, fn: (event: unknown) => void) {
        this.listeners.set(type, [...(this.listeners.get(type) ?? []), fn]);
      }
      postMessage(msg: unknown) { this.sent.push(msg); }
      terminate() {}
      reply(msg: ResponseMessage) {
        for (const fn of this.listeners.get('message') ?? []) fn({ data: msg });
      }
    }

    const fake = new StubWorker();
    const client = createLayoutWorker({ worker: fake as unknown as Worker, measure: 'canvas' });
    const promise = client.build({ markdown: '# Worker Transfer\n\nZero-copy binary VDT test.' }, undefined, { compact: true });
    const req = fake.sent.at(-1) as { id: number; compact?: boolean };
    expect(req.compact).toBe(true);
    fake.reply({
      kind: 'built',
      id: req.id,
      doc: null,
      compactVdt: bytes.buffer,
      stats: { passes: [], totalMs: 1 },
    });
    const received = await promise;
    expect(received).toEqual(doc);
    client.dispose();
  });

  it('exercises Rust postext-layout WASM pagination, balancing, orientation, and VDT primitives', async () => {
    const ok = await initLineBreaker();
    expect(ok).toBe(true);

    // 1. Orphan/widow split
    const splitAt = chooseParagraphSplitWasm(4, 3, {
      avoidOrphans: true,
      orphanMinLines: 2,
      orphanPenalty: 1000,
      avoidWidows: true,
      widowMinLines: 2,
      widowPenalty: 1000,
      slackWeight: 10,
    });
    expect(splitAt).toBe(2);

    // 2. Batch flow pagination
    const u32 = new Uint32Array(2 * BLOCK_U32_STRIDE);
    const f64 = new Float64Array(2 * BLOCK_F64_STRIDE);
    const flags = BLK_FLAG_CAN_SPLIT | BLK_FLAG_AVOID_WIDOWS | BLK_FLAG_AVOID_ORPHANS;
    for (let i = 0; i < 2; i++) {
      u32[i * BLOCK_U32_STRIDE] = 6;
      u32[i * BLOCK_U32_STRIDE + 1] = flags;
      u32[i * BLOCK_U32_STRIDE + 2] = 2;
      u32[i * BLOCK_U32_STRIDE + 3] = 2;
      f64[i * BLOCK_F64_STRIDE] = 16;
      f64[i * BLOCK_F64_STRIDE + 2] = 16;
      f64[i * BLOCK_F64_STRIDE + 3] = 1000;
      f64[i * BLOCK_F64_STRIDE + 4] = 1000;
      f64[i * BLOCK_F64_STRIDE + 5] = 10;
    }
    const flow = paginateFlowRunWasm({
      blockCount: 2,
      blocksU32: u32,
      blocksF64: f64,
      colHeight: 160,
      baselineGrid: 16,
      bodyLineHeight: 16,
      colsPerPage: 2,
      pageIndex: 0,
      colIndex: 0,
      usedHeight: 0,
      pendingSpacing: 0,
      blocksInCol: 0,
      trailingHeadings: 0,
      regainsUnder: false,
    });
    expect(flow).not.toBeNull();
    expect(flow!.blocksConsumed).toBe(2);
    expect(flow!.sliceCount).toBe(3);

    // 3. Column balancing height
    expect(balanceColumnHeightWasm([48, 32, 64, 48], 2, 16, 320)).toBe(112);
    expect(noteRowsWasm(151, 13, 9.5, 10, 24)).toBe(12);
    expect(noteRowsWasm(151, 0, 9.5, 10, 24)).toBe(14);
    expect(noteRowsWasm(19.49, 0, 9.5, 10, 4)).toBe(1);
    expect(noteRowsWasm(19.48, 0, 9.5, 10, 4)).toBe(0);

    // 4. Mirrored line orientation batch
    const mockLines = [
      { text: 'a b c', bbox: { x: 0, y: 0, width: 10, height: 10 }, baseline: 8, hyphenated: false, segments: [{}, {}, {}] },
      { text: 'x y z', bbox: { x: 0, y: 10, width: 10, height: 10 }, baseline: 18, hyphenated: false, segments: [{}, {}, {}], order: [2, 1, 0] },
    ] as unknown as VDTDocument['blocks'][number]['lines'];
    expect(orientMirroredLinesBatchWasm(mockLines)).toBe(true);
    expect(mockLines[0]!.order).toEqual([2, 1, 0]);
    expect(mockLines[1]!.order).toBeUndefined();

    // 5. VDT delta-varint & hash64/verify in WASM
    const nums = [100, 101, 102, 105, 110, 108, 0, -12];
    const enc = vdtDeltaEncodeI32Wasm(nums);
    expect(enc).not.toBeNull();
    expect(vdtDeltaDecodeI32Wasm(enc!, nums.length)).toEqual(nums);

    const doc = buildDocument({ markdown: '# WASM Verify\n\nCheck.' });
    const frame = encodeCompactVdt(doc);
    expect(vdtVerifyFrameWasm(frame)).toBe(true);
    expect(vdtHash64Wasm(frame, 16)).not.toBeNull();
  });
});

it('reads independent page, extension and scalar frames without assuming a document shape', () => {
  const values = [{ index: 3, blocks: [0, 7] }, { ['__proto__']: undefined, bytes: new Uint8Array([0, 172]) },
    undefined, null, -0, 'étude', [1, -3, 0, 1]];
  for (const value of values) {
    const bytes = encodeCompactVdt(value as unknown as VDTDocument);
    expect(decodeCompactValue(bytes)).toStrictEqual(value);
  }
  expect(() => decodeCompactValue(new Uint8Array())).toThrow(/invalid/);
});

describe('nativeDocument', () => {
  it('gives the renderers a document from the tree of a native session', () => {
    const config = { layout: { layoutType: 'single' as const } };
    const built = buildDocument({ markdown: '# Title\n\nOne paragraph of text.\n\nAnd another one.' }, config);
    // A session writes neither the configuration nor the flat list of blocks.
    const tree: Partial<VDTDocument> = { ...built };
    delete tree.config;
    delete tree.blocks;
    const doc = nativeDocument(encodeCompactVdt(tree as VDTDocument), config, { title: 'Book' });
    expect(doc.blocks.map((b) => b.id)).toEqual(built.blocks.map((b) => b.id));
    expect(doc.metadata.title).toBe('Book');
    expect(renderToHtml(doc)).toBe(renderToHtml({ ...built, metadata: doc.metadata }));
  });
  it('refuses the bytes of a page or a value', () => {
    expect(() => nativeDocument(encodeCompactVdt(null as unknown as VDTDocument))).toThrow(TypeError);
  });
});
