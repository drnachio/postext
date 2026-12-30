import { describe, it, expect, beforeAll } from 'vitest';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import fontkit from '@pdf-lib/fontkit';
import { PDFDict, PDFDocument, PDFName, PDFRawStream, decodePDFRawStream } from 'pdf-lib';
import { buildDocument, resolveParagraph } from 'postext';
import type { PostextConfig, Resource, TableCell, VDTDocument } from 'postext';
import { layoutFaces } from './layoutFaces.js';
import { renderToPdf } from '../pdf-backend/index.js';
import { parseFontString } from '../fontString.js';
import { loadComplexShaper, shapeRun } from '../complexShaping.js';
import { readStructTree, readAloud, readShows, elementsOf, spoken, type ReadElem, type Show, type Spoken } from './bidiReader.js';

// #2412: a regression suite for tagged (PDF/UA-1) output that mixes
// directions, read the way a screen reader reads it (`bidiReader.ts`): the
// structure tree in order, each element's marked content through the
// fonts' `/ToUnicode` maps and the `/ActualText` spans. One fixture (an
// English paragraph quoting Arabic and Hebrew, a vocalised Arabic
// paragraph justified with kashidas around Latin terms and numbers, a
// Hebrew paragraph with a Latin term, a table of the three scripts) is set
// in a classic Naskh (Amiri) and a modern sans (IBM Plex Sans Arabic), in
// an English book and in an Arabic one (a mirrored page). Every variant
// must read back word for word as written: no fused words, no run turned
// around, every word gap a real U+0020 glyph, `/Lang` on each change of
// script, no `/ReversedChars`. With VERAPDF=1 (the CI's veraPDF job) each
// file also passes PDF/UA-1, and with Poppler on the machine its words are
// checked against `pdftotext`.

const file = (url: string) => new Uint8Array(fs.readFileSync(new URL(url, import.meta.url)));
const AMIRI = file('../../../../apps/web/public/presets/alf-layla/fonts/Amiri-Regular.ttf');
// IBM Plex Sans Arabic and Hebrew as google/fonts ships them (OFL, `fixtures/bidi/OFL.txt`).
const PLEX_ARABIC = file('./fixtures/bidi/IBMPlexSansArabic-Regular.ttf');
const PLEX_HEBREW = file('./fixtures/bidi/IBMPlexSansHebrew-Regular.ttf');

/** The faces of each family, as a font stack of unicode-range slices: the
 *  Arabic face (which has Latin too) first, then the Hebrew one. */
const FAMILIES: Record<string, Uint8Array[]> = {
  Amiri: [AMIRI, PLEX_HEBREW],
  'IBM Plex Sans Arabic': [PLEX_ARABIC, PLEX_HEBREW],
};
layoutFaces(FAMILIES, { range: 'U+0590-05FF, U+FB1D-FB4F' });
const fontProvider = async (family: string) => FAMILIES[family] ?? FAMILIES.Amiri!;

const faces = new Map<Uint8Array, { hasGlyphForCodePoint(cp: number): boolean }>();
const covers = (bytes: Uint8Array, cp: number) => {
  if (!faces.has(bytes)) faces.set(bytes, fontkit.create(Buffer.from(bytes)) as unknown as { hasGlyphForCodePoint(cp: number): boolean });
  return faces.get(bytes)!.hasGlyphForCodePoint(cp);
};

/** A character of a script (a letter, or the mark the layout measures a
 *  word with no letter beside, `scriptMark`), not a digit, space or vowel. */
const SCRIPTED = /[\p{Script=Latin}\p{Script=Arabic}\p{Script=Hebrew}]/u;
/** A letter of each script: the face that has it is the script's. */
const SAMPLE: Array<[RegExp, string]> = [[/\p{Script=Latin}/u, 'n'], [/\p{Script=Arabic}/u, 'ب'], [/\p{Script=Hebrew}/u, 'א']];

/** Measures as the PDF sets the family's files (`fileRuns`, #725): a
 *  character of a script in the face that has the script's letters, any
 *  other in the face of the script around it (before, else after) when
 *  that face has it, else the first face that has it; each run shaped by
 *  HarfBuzz in its direction. Digits beside a Hebrew word (or the mark
 *  the layout measures them with) are the Hebrew face's. */
class HarfBuzzCtx {
  font = '';
  letterSpacing = '0px';
  direction = 'ltr';
  measureText(s: string): { width: number } {
    const parsed = parseFontString(this.font);
    const files = FAMILIES[parsed?.family ?? ''] ?? FAMILIES.Amiri!;
    const fileFor = (cp: number) => files.find((f) => covers(f, cp)) ?? files[0]!;
    const chars = [...s];
    const own = chars.map((c) => (SCRIPTED.test(c) ? fileFor(SAMPLE.find(([script]) => script.test(c))![1].codePointAt(0)!) : undefined));
    let total = 0;
    let run = '';
    let runFile: Uint8Array | undefined;
    const flush = () => {
      if (!run || !runFile) return;
      const shaped = shapeRun(runFile, run, { direction: resolveParagraph(run).paragraphLevel === 1 ? 'rtl' : 'ltr' });
      total += shaped ? shaped.glyphs.reduce((sum, g) => sum + g.xAdvance, 0) / shaped.upem : run.length * 0.5;
      run = '';
    };
    chars.forEach((c, i) => {
      const cp = c.codePointAt(0)!;
      const near = own[i] ?? own.slice(0, i).reverse().find(Boolean) ?? own.slice(i + 1).find(Boolean);
      const f = near && covers(near, cp) ? near : fileFor(cp);
      if (f !== runFile) flush();
      runFile = f;
      run += c;
    });
    flush();
    return { width: total * (parsed?.sizePx ?? 16) };
  }
}
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): HarfBuzzCtx {
    return new HarfBuzzCtx();
  }
};

const pt = (value: number) => ({ value, unit: 'pt' as const });
function config(family: string, locale: 'en' | 'ar'): PostextConfig {
  return {
    page: { width: pt(360), height: pt(560), dpi: 72, margins: { top: pt(30), bottom: pt(30), left: pt(30), right: pt(30) } },
    locale,
    direction: locale === 'ar' ? 'rtl' : 'ltr',
    layout: { layoutType: 'single' },
    header: { elements: [] },
    footer: { elements: [] },
    bodyText: { fontFamily: family, fontSize: pt(12), lineHeight: pt(22), firstLineIndent: pt(0), textAlign: 'justify', kashida: 'auto', hyphenation: { enabled: false } },
  };
}

const TITLE = 'Mixed directions';
const EN = 'The greeting :rtl[السلام عليكم]{lang=ar} means peace be upon you, and :rtl[שלום עולם]{lang=he} means hello world; both stay in reading order.';
const AR = 'تُكْتَبُ ٱلْعَرَبِيَّةُ مِنَ ٱلْيَمِينِ إِلَى ٱلْيَسَارِ، وَيَبْقَى :ltr[Unicode 15.1]{lang=en} فِيهَا كَمَا هُوَ. صَدَرَ ٱلْكِتَابُ سَنَةَ 2024 فِي ١٢ فَصْلًا، وَفِيهِ :ltr[PDF/UA-1]{lang=en} وَجَدَاوِلُ وَصُوَرٌ كَثِيرَةٌ لِلْقُرَّاءِ.';
const HE = 'הספר נכתב מימין לשמאל, והמונח :ltr[PDF/UA-1]{lang=en} והשנה 2024 נשמרים בסדרם. כל מילה נקראת בסדר הנכון.';
const markdown = [`# ${TITLE}`, EN, `:::paragraphs{dir=rtl lang=ar}\n${AR}\n:::`, `:::paragraphs{dir=rtl lang=he}\n${HE}\n:::`, '::resource{id="terms"}'].join('\n\n');
/** A paragraph's text as written, its isolates' marks taken out. */
const plain = (md: string) => md.replace(/:(?:rtl|ltr)\[([^\]]*)\]\{[^}]*\}/g, '$1');

const cell = (content: string, extra: Partial<TableCell> = {}): TableCell => ({ content, ...extra });
const ROWS = [['English', 'العربية', 'עברית'], ['peace', 'سَلَامٌ', 'שָׁלוֹם'], ['book 2024', 'كِتَابٌ ٢٠٢٤', 'ספר 2024']];
const resources: Resource[] = [{
  id: 'terms', typeId: 'table', kind: 'table', caption: 'Terms in three scripts.', altText: 'Terms in English, Arabic and Hebrew',
  createdAt: 0, updatedAt: 0,
  table: { model: { headerRowCount: 1, rows: ROWS.map((row, r) => row.map((c) => cell(c, r === 0 ? { isHeader: true } : {}))) } },
  placement: { position: 'here' },
}];

/** Normalised for comparison: canonically composed (a Hebrew letter's points come back in the order its glyphs hold them), white space (a line break included) as one space. */
const squeeze = (s: string) => s.normalize('NFC').replace(/\s+/g, ' ').trim();
const ARABIC = /\p{Script=Arabic}/u;
const HEBREW = /\p{Script=Hebrew}/u;
const LETTER = /\p{L}/u;

interface Variant {
  family: string;
  locale: 'en' | 'ar';
  doc: VDTDocument;
  bytes: Uint8Array;
  pdf: PDFDocument;
  tree: ReadElem;
}
const VARIANTS: Array<Pick<Variant, 'family' | 'locale'>> = [
  { family: 'Amiri', locale: 'en' },
  { family: 'Amiri', locale: 'ar' },
  { family: 'IBM Plex Sans Arabic', locale: 'en' },
  { family: 'IBM Plex Sans Arabic', locale: 'ar' },
];
const built = new Map<string, Variant>();
const nameOf = (v: Pick<Variant, 'family' | 'locale'>) => `${v.family}, ${v.locale === 'ar' ? 'an Arabic book (mirrored page)' : 'an English book'}`;

/** The document's top-level elements (under `Document`). */
const top = (v: Variant): ReadElem[] => (v.tree.kids[0] as ReadElem).kids.filter((k): k is ReadElem => 'kids' in k);
const paragraphs = (v: Variant) => top(v).filter((e) => e.type === 'P');
/** A piece's language: its own or the document's. */
const langOf = (v: Variant, s: Spoken) => s.lang ?? v.locale;
/** The language a piece of text must be read in. */
const scriptLang = (text: string, otherwise: string) => (ARABIC.test(text) ? 'ar' : HEBREW.test(text) ? 'he' : otherwise);

const hasPdftotext = spawnSync('pdftotext', ['-v'], { encoding: 'utf8' }).status === 0;
const hasVerapdf = process.env.VERAPDF === '1' && spawnSync('verapdf', ['--version'], { encoding: 'utf8' }).status === 0;
function withFile<T>(v: Variant, run: (file: string) => T): T {
  const file = path.join(os.tmpdir(), `postext-bidi-${process.pid}-${v.family.replace(/\W/g, '')}-${v.locale}.pdf`);
  fs.writeFileSync(file, v.bytes);
  try {
    return run(file);
  } finally {
    fs.unlinkSync(file);
  }
}

beforeAll(async () => {
  expect(await loadComplexShaper()).toBe(true);
  for (const v of VARIANTS) {
    const doc = buildDocument({ markdown, resources, metadata: { title: TITLE } } as Parameters<typeof buildDocument>[0], config(v.family, v.locale));
    const bytes = await renderToPdf(doc, { fontProvider });
    const pdf = await PDFDocument.load(bytes);
    built.set(nameOf(v), { ...v, doc, bytes, pdf, tree: readStructTree(pdf) });
  }
}, 120_000);

describe.each(VARIANTS.map(nameOf))('mixed directions in a tagged PDF (#2412): %s', (name) => {
  const v = () => built.get(name)!;

  it('lays the fixture out on one page, the Arabic paragraph justified with kashidas', () => {
    expect(v().doc.pages).toHaveLength(1);
    const lines = v().doc.blocks.flatMap((b) => b.lines);
    expect(lines.some((l) => l.kashida !== undefined || l.segments?.some((s) => s.kashida))).toBe(true);
  });

  it('declares the book\'s language and tags a heading, three paragraphs and a table', () => {
    expect(v().pdf.catalog.get(PDFName.of('Lang'))?.toString()).toBe(`(${v().locale})`);
    expect(top(v()).map((e) => e.type)).toEqual(['H1', 'P', 'P', 'P', 'Table']);
    expect(squeeze(readAloud(top(v())[0]!))).toBe(TITLE);
  });

  it('reads every paragraph as written, word for word, in logical order', () => {
    expect(paragraphs(v()).map((p) => squeeze(readAloud(p)))).toEqual([EN, AR, HE].map(plain));
  });

  it('separates every two words on a line with a real U+0020 glyph, never a gap', () => {
    for (const p of paragraphs(v())) {
      const pieces = spoken(p);
      // Line breaks aside, each space read is a space glyph shown, and no
      // span reads a space in place of one.
      const spaceGlyphs = pieces.filter((s) => s.show.kind === 'glyphs' && s.show.text === ' ').length;
      expect(spaceGlyphs).toBe((readShows(pieces).match(/ /g) ?? []).length);
      expect(spaceGlyphs).toBeGreaterThan(10);
      expect(pieces.filter((s) => s.show.kind === 'actual' && /\s/.test(s.show.text))).toEqual([]);
      // Nor does a span read as nothing: kashidas read with the letter they
      // extend, so no reader that places text by its glyphs cuts the word
      // at the gap they would leave.
      expect(pieces.filter((s) => s.show.kind === 'actual' && s.show.text === '')).toEqual([]);
    }
  });

  it('sets /Lang wherever the script changes: Arabic, Hebrew and the English terms', () => {
    const pieces = paragraphs(v()).flatMap((p) => spoken(p)).filter((s) => LETTER.test(s.show.text));
    for (const s of pieces) expect(langOf(v(), s), s.show.text).toBe(scriptLang(s.show.text, langOf(v(), s)));
    const [, ar, he] = paragraphs(v());
    const terms = (p: ReadElem) => spoken(p).filter((s) => /^[\x21-\x7e]+$/.test(s.show.text) && /[A-Za-z0-9]/.test(s.show.text) && s.show.text !== '2024');
    expect(terms(ar!).map((s) => s.show.text)).toEqual(['Unicode', '15.1', 'PDF/UA-1']);
    expect(terms(he!).map((s) => s.show.text)).toEqual(['PDF/UA-1']);
    for (const s of [...terms(ar!), ...terms(he!)]) expect(langOf(v(), s), s.show.text).toBe('en');
  });

  it('reads the table row by row, cell by cell, each header scoped to its column', () => {
    const tables = elementsOf(v().tree, 'Table');
    expect(tables).toHaveLength(1);
    const rows = elementsOf(tables[0]!, 'TR');
    const cells = rows.map((r) => r.kids.filter((c): c is ReadElem => 'kids' in c));
    expect(cells.map((r) => r.map((c) => c.type))).toEqual([['TH', 'TH', 'TH'], ['TD', 'TD', 'TD'], ['TD', 'TD', 'TD']]);
    expect(cells[0]!.map((c) => c.scope)).toEqual(['Column', 'Column', 'Column']);
    expect(cells.map((r) => r.map((c) => squeeze(readAloud(c))))).toEqual(ROWS);
    for (const s of cells.flat().flatMap((c) => spoken(c)).filter((x) => LETTER.test(x.show.text))) {
      expect(langOf(v(), s), s.show.text).toBe(scriptLang(s.show.text, langOf(v(), s)));
    }
    const caption = squeeze(readAloud(elementsOf(tables[0]!, 'Caption')[0]!));
    expect(caption).toBe(`${v().locale === 'ar' ? 'جدول ١-١.' : 'Table 1.1.'} Terms in three scripts.`);
  });

  it('writes no /ReversedChars anywhere in the file', () => {
    let elems = 0;
    for (const [, obj] of v().pdf.context.enumerateIndirectObjects()) {
      const text = obj instanceof PDFRawStream ? new TextDecoder('latin1').decode(decodePDFRawStream(obj).decode()) : obj.toString();
      expect(text).not.toContain('ReversedChars');
      if (obj instanceof PDFDict && obj.get(PDFName.of('Type')) === PDFName.of('StructElem')) elems++;
    }
    expect(elems).toBeGreaterThan(20);
  });

  it.skipIf(!hasPdftotext)('reads the same words in Poppler (pdftotext)', () => {
    const text = withFile(v(), (file) => spawnSync('pdftotext', ['-enc', 'UTF-8', file, '-'], { encoding: 'utf8' }).stdout);
    // Poppler wraps runs in embedding controls. A vocalised word is left
    // out: Poppler sets a raised mark apart now and then.
    const trim = (w: string) => w.replace(/^[.,;،]+|[.,;،]+$/g, '');
    const words = new Set(text.replace(/\p{Bidi_C}/gu, ' ').split(/\s+/).map(trim));
    const expected = [EN, HE, 'peace', 'book 2024', 'ספר 2024'].flatMap((t) => plain(t).split(/\s+/)).map(trim);
    expect(expected.filter((w) => w && !words.has(w))).toEqual([]);
  });

  it.skipIf(!hasVerapdf)('passes veraPDF (PDF/UA-1)', () => {
    const out = withFile(v(), (file) => spawnSync('verapdf', ['--flavour', 'ua1', '--format', 'text', file], { encoding: 'utf8' }));
    expect(out.stdout).toMatch(/^PASS /m);
  }, 120_000);
});

describe('the reader of the suite (#2412)', () => {
  // The suite is only as good as its reader: it must fail on the
  // regressions it guards against.
  const piece = (text: string, y = 0, kind: Show['kind'] = 'glyphs'): Spoken => ({ show: { text, kind, y }, lang: undefined, path: ['P'] });
  const space = piece(' ');

  it('turns a right-to-left word painted in visual order back, its digits kept', () => {
    // كتاب, then سنة ١٤٤٥ as one show, each stored left to right on the sheet.
    expect(readShows([piece('باتك'), space, piece('١٤٤٥ ةنس')])).toBe('كتاب سنة ١٤٤٥');
    // A vocalised word in two shows (a cluster read through its span, the
    // last one's mark stored before its letter): the shows right to left,
    // the span as written.
    expect(readShows([piece('ُب'), piece('كَتَ', 0, 'actual')])).toBe('كَتَبُ');
  });

  it('reads words fused when no space glyph separates them, and a new line as a break', () => {
    expect(readShows([piece('peace'), piece('be')])).toBe('peacebe');
    expect(readShows([piece('peace'), space, piece('be')])).toBe('peace be');
    expect(readShows([piece('peace'), piece('be', 20)])).toBe('peace\nbe');
  });

  it('reads a run painted or tagged out of logical order out of order', () => {
    expect(readShows([piece('مالسلا'), space, piece('مكيلع')])).toBe('السلام عليكم');
    expect(readShows([piece('مكيلع'), space, piece('مالسلا')])).toBe('عليكم السلام');
  });
});
