import { describe, it, expect, afterEach } from 'vitest';
import { buildDocument } from '../../pipeline/build.js';
import { formatWarning } from '../../pipeline/contentWarnings.js';
import { rangesHave, sfntCodePointRanges, type CodePointRanges } from '../../fonts/cmap.js';
import { minimalFont } from '../../fonts/minimalFont.js';
import { forgetFontCoverage, glyphFallbacks, readDocumentTexts, registerFontCoverage, skippedChar, GLYPH_FALLBACK_LISTED, SKIPPED } from '../../fonts/glyphFallback.js';
import { glyphFallbackPlaces } from '../../fonts/glyphPlaces.js';
import { fontStringFamilies, parseFontString } from '../../measure/fontString.js';
import type { ContentWarning, VDTDocument } from '../../vdt.js';

// #1105: a character the text sets in a face that has no glyph for it was
// taken from another face without a word. The build now says so, once per
// face, with the characters and the face that drew them.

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

/** A file with only a `cmap` table holding `subtable` (platform 3,
 *  encoding `encoding`): what the reader needs. */
function sfntWithCmap(subtable: number[], encoding = 1): Uint8Array {
  const cmap = [0, 0, 0, 1, 0, 3, 0, encoding, 0, 0, 0, 12, ...subtable];
  const header = [0, 1, 0, 0, 0, 1, 0, 16, 0, 0, 0, 0];
  const offset = 12 + 16;
  const rec = [...'cmap'].map((c) => c.charCodeAt(0)).concat([0, 0, 0, 0, 0, 0, 0, offset, 0, 0, (cmap.length >> 8) & 0xff, cmap.length & 0xff]);
  return Uint8Array.from([...header, ...rec, ...cmap]);
}
const u16 = (v: number) => [(v >> 8) & 0xff, v & 0xff];
const u32 = (v: number) => [...u16((v >>> 16) & 0xffff), ...u16(v & 0xffff)];

/** A format 4 subtable mapping each [start, end] segment with idDelta. */
function format4(segments: [number, number, number][]): number[] {
  const segs = [...segments, [0xffff, 0xffff, 1] as [number, number, number]];
  const n = segs.length;
  const body = [
    ...u16(n * 2), ...u16(0), ...u16(0), ...u16(0),
    ...segs.flatMap(([, end]) => u16(end)), ...u16(0),
    ...segs.flatMap(([start]) => u16(start)),
    ...segs.flatMap(([, , delta]) => u16(delta & 0xffff)),
    ...segs.flatMap(() => u16(0)),
  ];
  return [...u16(4), ...u16(6 + body.length), ...u16(0), ...body];
}

function format12(groups: [number, number, number][]): number[] {
  return [...u16(12), ...u16(0), ...u32(16 + groups.length * 12), ...u32(0), ...u32(groups.length), ...groups.flatMap(([a, b, g]) => [...u32(a), ...u32(b), ...u32(g)])];
}

const LATIN: CodePointRanges = [[0x20, 0x7e]];

afterEach(() => forgetFontCoverage());

describe('#1105: the cmap reader', () => {
  it('reads the format 13 cmap of a minimal font', () => {
    const ranges = sfntCodePointRanges(minimalFont({ family: 'Probe', ranges: [[0x41, 0x5a], [0x2190, 0x2193]], advanceEm: 1 }))!;
    expect(ranges).toEqual([[0x41, 0x5a], [0x2190, 0x2193]]);
  });

  it('reads a format 4 subtable, leaving out the code that maps to .notdef', () => {
    // 0x41–0x45 map to glyphs 1–5; 0x60–0x62 with delta -0x61 send 0x61 to 0.
    const ranges = sfntCodePointRanges(sfntWithCmap(format4([[0x41, 0x45, -0x40], [0x60, 0x62, -0x61]])))!;
    expect(ranges).toEqual([[0x41, 0x45], [0x60, 0x60], [0x62, 0x62]]);
  });

  it('reads a format 12 subtable over the BMP', () => {
    const ranges = sfntCodePointRanges(sfntWithCmap(format12([[0x1f600, 0x1f602, 3], [0x30, 0x39, 10]]), 10))!;
    expect(rangesHave(ranges, 0x1f601)).toBe(true);
    expect(rangesHave(ranges, 0x35)).toBe(true);
    expect(rangesHave(ranges, 0x40)).toBe(false);
  });

  it('answers null for what is not a TrueType or OpenType file', () => {
    expect(sfntCodePointRanges(Uint8Array.from([0x77, 0x4f, 0x46, 0x32, 0, 0, 0, 0, 0, 0, 0, 0]))).toBeNull();
    expect(sfntCodePointRanges(new Uint8Array(4))).toBeNull();
  });
});

describe('#1105: font lists', () => {
  it('lists every family of a shorthand', () => {
    expect(fontStringFamilies('italic 700 16px "Subset Sans", \'Wide, Serif\', serif')).toEqual(['Subset Sans', 'Wide, Serif', 'serif']);
    expect(fontStringFamilies('16px Lora')).toEqual(['Lora']);
  });
});

describe('#1105: glyphFallback warnings', () => {
  const build = (markdown: string, family = 'Subset Sans') =>
    buildDocument({ markdown }, { page: { dpi: 100 }, layout: { layoutType: 'single' }, bodyText: { fontFamily: family }, headings: { fontFamily: family } });
  const glyphWarnings = (warnings: readonly ContentWarning[] | undefined) =>
    (warnings ?? []).filter((w): w is Extract<ContentWarning, { kind: 'glyphFallback' }> => w.kind === 'glyphFallback');

  it('names the characters a subset face lacks, from the cmap of its file', () => {
    registerFontCoverage('Subset Sans', 400, 'normal', minimalFont({ family: 'Subset Sans', ranges: LATIN, advanceEm: 0.5 }));
    const doc = build('An arrow → here, and ← back → again.');
    const found = glyphWarnings(doc.contentWarnings);
    expect(found).toEqual([{ kind: 'glyphFallback', family: 'Subset Sans', weight: 400, style: 'normal', characters: ['→', '←'], count: 2 }]);
    const message = formatWarning(found[0]!);
    expect(message).toContain('"Subset Sans" 400 has no glyph for 2 characters (→ ←)');
    expect(message).toContain('a face the system picks');
  });

  it('names the family of a font list that drew them', () => {
    registerFontCoverage('Subset Sans', 400, 'normal', LATIN);
    registerFontCoverage('Wide Serif', 400, 'normal', [[0x20, 0x7e], [0x2190, 0x21ff]]);
    const font = '400 16px "Subset Sans", "Wide Serif", serif';
    const line = { text: 'a → b', bbox: { x: 0, y: 0, width: 10, height: 10 }, baseline: 8, hyphenated: false, segments: [{ kind: 'text' as const, text: 'a → b', width: 10, fontString: font }] };
    const doc = { blocks: [{ lines: [line], fontString: font }], pages: [] } as unknown as VDTDocument;
    const [w] = glyphFallbacks(doc);
    expect(w).toMatchObject({ family: 'Subset Sans', characters: ['→'], supplier: 'Wide Serif' });
    expect(formatWarning({ kind: 'glyphFallback', ...w! })).toContain('the face of "Wide Serif" draws them');
  });

  it('gives one warning per face across documents, its list capped', () => {
    registerFontCoverage('Subset Sans', 400, 'normal', [[0x20, 0x7e]]);
    const greek = 'αβγδεζηθικλμνξοπρστυφχψω';
    const a = build(`Greek ${greek.slice(0, 12)}.`);
    const b = build(`More ${greek} and ${greek.slice(0, 3)}.`);
    const merged = glyphFallbacks([a, b]);
    expect(merged).toHaveLength(1);
    expect(merged[0]!.count).toBe(greek.length);
    expect(merged[0]!.characters).toHaveLength(Math.min(GLYPH_FALLBACK_LISTED, greek.length));
    expect(merged[0]!.characters.slice(0, 3)).toEqual(['α', 'β', 'γ']);
  });

  it('reads a slice by its unicode-range and adds the slices of a face up', () => {
    const all = minimalFont({ family: 'Subset Sans', ranges: [[0x20, 0x7e], [0x391, 0x3c9]], advanceEm: 0.5 });
    registerFontCoverage('Subset Sans', 400, 'normal', all, 'U+0000-00FF');
    expect(glyphFallbacks(build('Alpha α.'))[0]?.characters).toEqual(['α']);
    registerFontCoverage('Subset Sans', 400, 'normal', all, 'U+0370-03FF');
    expect(glyphFallbacks(build('Alpha α.'))).toEqual([]);
  });

  it('checks nothing for a face no source knows, nor marks, spaces and joiners', () => {
    expect(glyphWarnings(build('An arrow → here.').contentWarnings)).toEqual([]);
    registerFontCoverage('Subset Sans', 400, 'normal', LATIN);
    expect(glyphWarnings(build('Café a b‍c.').contentWarnings)).toEqual([]);
  });

  it('stays quiet behind debug.warnings.missingFont: false', () => {
    registerFontCoverage('Subset Sans', 400, 'normal', LATIN);
    const doc = buildDocument({ markdown: 'An arrow → here.' }, { bodyText: { fontFamily: '"Subset Sans", serif' }, debug: { warnings: { missingFont: false } } });
    expect(glyphWarnings(doc.contentWarnings)).toEqual([]);
  });

  it('skips the same characters with and without the pattern (#1606)', () => {
    for (let code = 0; code < 0x3000; code++) {
      const ch = String.fromCodePoint(code);
      expect(skippedChar(ch), `U+${code.toString(16)}`).toBe(SKIPPED.test(ch));
    }
  });

  it('finds the same faces and places from a reading of the document as by reading it again (#1635)', () => {
    // The bold face has every character; the regular one lacks the arrow
    // and the Greek. A face whose characters are all there is not looked
    // into a second time, the other is, text by text.
    registerFontCoverage('Subset Sans', 400, 'normal', LATIN);
    registerFontCoverage('Subset Sans', 700, 'normal', [[0x20, 0x7e], [0x370, 0x3ff], [0x2190, 0x21ff]]);
    const doc = buildDocument(
      { markdown: 'An arrow → here.\n\n**A bold arrow → and π here.**\n\nPlain π, **bold π**, plain again →.\n\nNo arrow here.' },
      { bodyText: { fontFamily: '"Subset Sans", serif' }, debug: { warnings: { missingFont: false } } },
    );
    const reading = readDocumentTexts(doc);
    expect(glyphFallbacks(doc, { reading })).toEqual(glyphFallbacks(doc));
    const places = glyphFallbackPlaces(doc, { reading });
    expect(places).toEqual(glyphFallbackPlaces(doc));
    expect(places.map((p) => [p.weight, p.characters.join('')])).toEqual([[400, '→'], [400, 'π→']]);
    // A reading that knows nothing of a shorthand leaves it to the search.
    expect(glyphFallbackPlaces(doc, { reading: { chars: new Map(), texts: new Map() } })).toEqual(places);
  });

  it('answers from the files registered now, after others were asked (#1635)', () => {
    registerFontCoverage('Subset Sans', 400, 'normal', LATIN);
    expect(glyphWarnings(build('An arrow → here.').contentWarnings)).toHaveLength(1);
    registerFontCoverage('Subset Sans', 400, 'normal', [[0x2190, 0x21ff]]);
    expect(glyphWarnings(build('An arrow → here.').contentWarnings)).toEqual([]);
    forgetFontCoverage(['Subset Sans']);
    registerFontCoverage('Subset Sans', 400, 'normal', LATIN);
    expect(glyphWarnings(build('An arrow → here.').contentWarnings)).toHaveLength(1);
  });

  it('reports a character every paragraph that sets it, however often the text repeats (#1606)', () => {
    registerFontCoverage('Subset Sans', 400, 'normal', LATIN);
    const doc = buildDocument({ markdown: 'An arrow → here.\n\nAn arrow → here.\n\nNo arrow here.\n\nAn arrow → here, and → there.' }, { bodyText: { fontFamily: '"Subset Sans", serif' } });
    const places = (doc.contentWarnings ?? []).filter((w) => w.kind === 'glyphFallbackAt');
    expect(places.map((w) => (w.kind === 'glyphFallbackAt' ? w.characters : []))).toEqual([['→'], ['→'], ['→']]);
    expect(new Set(places.map((w) => (w.kind === 'glyphFallbackAt' ? w.blockId : ''))).size).toBe(3);
    const faces = glyphWarnings(doc.contentWarnings);
    expect(faces).toHaveLength(1);
  });

  it('catches missing glyphs in ordered-list markers in running text and composed frames (#2306)', () => {
    // Subset covering space, '.', '1', 'I' (no '5') — mirrors the exact repro in #2306.
    const SUBSET: [number, number][] = [[0x20, 0x20], [0x2e, 0x2e], [0x31, 0x31], [0x49, 0x49]];
    registerFontCoverage('Subset Sans', 400, 'normal', SUBSET);
    registerFontCoverage('Subset Sans', 700, 'normal', SUBSET);

    // Running text
    const flowDoc = buildDocument(
      { markdown: '5. III\n' },
      { bodyText: { fontFamily: 'Subset Sans', fontWeight: 400 } },
    );
    const flowFaces = glyphWarnings(flowDoc.contentWarnings);
    const flowPlaces = (flowDoc.contentWarnings ?? []).filter((w) => w.kind === 'glyphFallbackAt');
    expect(flowFaces).toHaveLength(1);
    expect(flowFaces[0]!.characters).toContain('5');
    expect(flowFaces[0]!.weight).toBe(700);
    expect(flowPlaces).toHaveLength(1);
    expect(flowPlaces[0]!.kind === 'glyphFallbackAt' && flowPlaces[0]!.characters).toContain('5');

    // Composed frame
    const pt = (v: number) => ({ value: v, unit: 'pt' as const });
    const composedDoc = buildDocument(
      { markdown: '::::page{template="p"}\n:::frame{slot="body"}\n5. III\n:::\n::::\n' },
      {
        bodyText: { fontFamily: 'Subset Sans', fontWeight: 400 },
        pageTemplates: [{
          id: 'p',
          header: false,
          footer: false,
          frames: [{
            name: 'body',
            width: pt(200),
            height: pt(100),
            placement: { anchor: { to: 'page', edge: 'top-left' }, offset: { x: pt(40), y: pt(40) } },
          }],
        }],
      },
    );
    const compFaces = glyphWarnings(composedDoc.contentWarnings);
    const compPlaces = (composedDoc.contentWarnings ?? []).filter((w) => w.kind === 'glyphFallbackAt');
    expect(compFaces).toHaveLength(1);
    expect(compFaces[0]!.characters).toContain('5');
    expect(compPlaces).toHaveLength(1);
    expect(compPlaces[0]!.kind === 'glyphFallbackAt' && compPlaces[0]!.characters).toContain('5');

    // Supplying '5' on the marker face eliminates both warnings
    registerFontCoverage('Subset Sans', 700, 'normal', [...SUBSET, [0x35, 0x35]]);
    const fixedDoc = buildDocument(
      { markdown: '5. III\n' },
      { bodyText: { fontFamily: 'Subset Sans', fontWeight: 400 } },
    );
    expect(glyphWarnings(fixedDoc.contentWarnings)).toEqual([]);
    expect((fixedDoc.contentWarnings ?? []).filter((w) => w.kind === 'glyphFallbackAt')).toEqual([]);
  });
});

describe('#2534 running text coverage', () => {
  const title = '첫 번째 장';
  const face = 'Narrow Header';
  const other = 'Wide Heading';
  const weight = 600;
  const pt = (value: number) => ({ value, unit: 'pt' as const });
  const slot = (parity: 'all' | 'even' = 'all') => ({ elements: [{
    id: 'mark', kind: 'text' as const, parity, content: title, fontFamily: face,
    fontSize: pt(8), fontWeight: weight, placement: { anchor: { to: 'container' as const, edge: 'top-left' as const } },
  }] });
  function registerBook() {
    registerFontCoverage('Open Sans', 600, 'normal', LATIN);
    registerFontCoverage(other, 700, 'normal', [[0x20, 0x7e], [0xac00, 0xd7a3]]);
    registerFontCoverage('Wide Body', 400, 'normal', [[0x20, 0x7e], [0xac00, 0xd7a3]]);
  }
  const book = { headings: { fontFamily: other }, bodyText: { fontFamily: 'Wide Body' } };
  const manuscript = { markdown: '# ' + title + '\n\nOne.\n\n:::pagebreak\n\nTwo.' };
  const font = (doc: VDTDocument, kind: 'header' | 'footer', page = 1) =>
    doc.pages[page]![kind]?.blocks.find(b => b.kind === 'text')?.fontString;
  it('chooses a covering family before measuring, using the actual expanded string', () => {
    registerBook();
    const mixed = buildDocument(manuscript, { ...book, locale: 'en' });
    expect(font(mixed, 'header')).toMatch(/^700 .*Wide Heading/);
    expect(font(mixed, 'footer')).toMatch(/^600 .*Open Sans/);
    expect(glyphFallbacks(mixed)).toEqual([]);
    const korean = buildDocument(manuscript, { ...book, locale: 'ko' });
    expect(font(korean, 'footer')).toMatch(/^700 .*Wide Heading/);
    const body = buildDocument({ markdown: '---\ntitle: ' + title + '\n---\n\nText.' },
      { ...book, locale: 'en', headings: { fontFamily: 'Open Sans' } });
    expect(parseFontString(font(body, 'header', 0)!)).toMatchObject({ weight: 400, family: 'Wide Body' });
    expect(glyphFallbacks(body)).toEqual([]);
  });
  it('preserves explicit designs and leaves a warning if no family covers the whole string', () => {
    registerBook();
    registerFontCoverage(face, weight, 'normal', LATIN);
    const doc = buildDocument(manuscript, { ...book, locale: 'ko', header: slot() });
    expect(font(doc, 'header')).toMatch(/^600 .*Narrow Header/);
    expect(glyphFallbacks(doc)).toMatchObject([{ family: face, count: 4 }]);
    const partial = buildDocument({ markdown: manuscript.markdown.replace(title, title + 'अ') },
      { ...book, locale: 'ko' });
    expect(font(partial, 'header')).toMatch(/^600 .*Open Sans/);
    expect(glyphFallbacks(partial).some(w => w.family === 'Open Sans' && w.characters.includes('अ'))).toBe(true);
  });
  it('threads the edition into workers and invalidates layouts when the edition changes', async () => {
    registerBook();
    const { buildBundle, buildBundleParallel, layOutChapter } = await import('../../bundle/book.js');
    const { createBundleLayoutCache } = await import('../../bundle/layoutCache.js');
    const { createMeasurementCache } = await import('../../measure/index.js');
    const layoutCache = createBundleLayoutCache();
    const bundle = { chapters: [manuscript], config: book, locale: 'en' };
    const [english] = buildBundle(bundle, { layoutCache });
    expect(font(english!, 'footer')).toContain('Open Sans');
    const [korean] = buildBundle({ ...bundle, locale: 'ko' }, { layoutCache });
    expect(font(korean!, 'footer')).toContain(other);
    const [override] = buildBundle({ ...bundle, locale: 'ko', config: { ...book, locale: 'en' } });
    expect(font(override!, 'footer')).toContain('Open Sans');
    const [worker] = await buildBundleParallel({ ...bundle, locale: 'ko' }, {
      layOutChapters: async jobs => jobs.map(job => layOutChapter(job, { config: book, resources: [], cache: createMeasurementCache() })),
    });
    expect(font(worker!, 'footer')).toBe(font(korean!, 'footer'));
  });
  it('reports the printed characters once in a repeated header or footer', () => {
    registerFontCoverage(face, weight, 'normal', LATIN);
    for (const kind of ['header', 'footer'] as const) {
      const doc = buildDocument({ markdown: 'One.\n\n:::pagebreak\n\nTwo.' }, { [kind]: slot() });
      const missing = (doc.contentWarnings ?? []).filter(w => w.kind === 'glyphFallback');
      expect(missing).toMatchObject([{ family: face, weight, characters: ['첫', '번', '째', '장'], count: 4 }]);
      expect(glyphFallbacks(doc)).toMatchObject(missing.map(({ family, characters }) => ({ family, characters })));
    }
  });
  it('skips elements that are not painted', () => {
    registerFontCoverage(face, weight, 'normal', LATIN);
    const doc = buildDocument({ markdown: 'One.' }, { header: slot('even') });
    expect(glyphFallbacks(doc)).toEqual([]);
  });
  it('checks run faces instead of attributing the concatenation to the block', () => {
    registerFontCoverage(face, weight, 'normal', LATIN);
    registerFontCoverage(other, 400, 'normal', [[0xac00, 0xd7a3]]);
    const line = { text: 'A장', runs: [
      { fontString: '600 12px Narrow Header', text: 'A' },
      { fontString: '400 12px Wide Heading', text: '장' },
    ] };
    const block = { kind: 'text', fontString: '600 12px Narrow Header', lines: [line, { text: 'B' }] };
    const doc = { blocks: [], pages: [{ columns: [], header: { blocks: [block] } }] } as unknown as VDTDocument;
    expect(glyphFallbacks(doc)).toEqual([]);
    const { chars } = readDocumentTexts(doc);
    expect([...chars.get(block.fontString)!]).toEqual(['A', 'B']);
    expect([...chars.get(line.runs[1]!.fontString)!]).toEqual(['장']);
  });
});
