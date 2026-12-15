import { afterEach, beforeEach, describe, expect, it } from 'bun:test';
import { readFileSync } from 'node:fs';
import fontkit from '@pdf-lib/fontkit';
import { harfbuzzWasm } from '../assets';
import {
  DEFAULT_STATE,
  forgetMeasuredFaces,
  hheaMetrics,
  installFontFileMeasure,
  measureFromFontFile,
  noteMeasuredFace,
  useHarfBuzz,
  instantiateHarfBuzzSync,
  type ContextState,
} from 'postext/shaping';

const hb = instantiateHarfBuzzSync(harfbuzzWasm() as Uint8Array<ArrayBuffer>);

// #1942 (from #1937): the command line measures text from the font files
// with HarfBuzz, so a book breaks the same on Linux, macOS and Windows.
// Every expectation here comes from the font file itself, never from
// Skia, whose widths depend on the OS this test runs on.

const fontFile = (name: string) => new Uint8Array(readFileSync(new URL(`../../fonts/${name}`, import.meta.url)));
const presetFont = (path: string) => new Uint8Array(readFileSync(new URL(`../../../../apps/web/public/presets/${path}`, import.meta.url)));
const REGULAR = fontFile('EBGaramond-400.ttf');
const BOLD = fontFile('EBGaramond-700.ttf');
// Arabic (#1943), and a face that kerns only through a legacy `kern` table.
const AMIRI = presetFont('alf-layla/fonts/Amiri-Regular.ttf');
const FELL = presetFont('paradise-lost/fonts/IMFellEnglish-Regular.ttf');
const PX = 14;

interface FontkitFont {
  unitsPerEm: number;
  layout(text: string, features?: Record<string, boolean>): { positions: { xAdvance: number }[] };
}
const open = (bytes: Uint8Array) => fontkit.create(bytes as unknown as Buffer) as unknown as FontkitFont & { glyphForCodePoint(cp: number): { advanceWidth: number } };
const regular = open(REGULAR);
const amiri = open(AMIRI);
const fell = open(FELL);

/** The width of `text` at {@link PX}: its design advances with GPOS (or
 *  the legacy `kern` table, which fontkit and the PDF apply too). */
function designWidth(text: string, features?: Record<string, boolean>, font: FontkitFont = regular): number {
  return (font.layout(text, features).positions.reduce((sum, p) => sum + p.xAdvance, 0) * PX) / font.unitsPerEm;
}

/** The advance of one character's glyph, unshaped. */
function advance(font: ReturnType<typeof open>, ch: string): number {
  return (font.glyphForCodePoint(ch.codePointAt(0)!).advanceWidth * PX) / font.unitsPerEm;
}

function state(changes: Partial<ContextState> = {}): ContextState {
  return { ...DEFAULT_STATE, font: `${PX}px "EB Garamond", serif`, ...changes };
}

beforeEach(() => {
  useHarfBuzz(hb);
  noteMeasuredFace('EB Garamond', 400, 'normal', REGULAR);
  noteMeasuredFace('EB Garamond', 700, 'normal', BOLD);
  noteMeasuredFace('Amiri', 400, 'normal', AMIRI);
  noteMeasuredFace('IM Fell English', 400, 'normal', FELL);
});
afterEach(() => forgetMeasuredFaces());

describe('text measured from the font files (#1942)', () => {
  it('a word is as wide as the font\'s advances and kerning make it', () => {
    for (const word of ['officers', 'responsibility', 'AVATAR', 'Tower, yes.', 'Съешь', 'ἐπιστήμης']) {
      expect(measureFromFontFile(state(), word)!.width).toBeCloseTo(designWidth(word), 9);
    }
  });

  it('chooses the face the font shorthand asks for', () => {
    const bold = measureFromFontFile(state({ font: `700 ${PX}px "EB Garamond"` }), 'officers')!.width;
    expect(bold).toBeGreaterThan(measureFromFontFile(state(), 'officers')!.width);
  });

  it('kerning off is the advances alone', () => {
    expect(measureFromFontFile(state({ fontKerning: 'none' }), 'AVATAR')!.width).toBeCloseTo(designWidth('AVATAR', { kern: false }), 9);
  });

  it('letter spacing follows every glyph but an invisible one and turns ligatures off', () => {
    const spaced = (text: string) => measureFromFontFile(state({ letterSpacing: '2px' }), text)!.width;
    const plain = (text: string) => measureFromFontFile(state(), text)!.width;
    // The pair still kerns; only the ligature goes.
    expect(spaced('fi')).toBeCloseTo(designWidth('fi', { liga: false }) + 4, 9);
    expect(plain('fi')).toBeLessThan(designWidth('fi', { liga: false }));
    // A soft hyphen takes none; a mark of its own takes some, as on a canvas.
    expect(spaced('co­op')).toBeCloseTo(plain('coop') - (plain('coop') - plain('co') - plain('op')) + 8, 9);
    expect(spaced('x́̂') - plain('x́̂')).toBeCloseTo(6, 9);
  });

  it('word spacing follows every space and tab', () => {
    const delta = (text: string) => measureFromFontFile(state({ wordSpacing: '3px' }), text)!.width - measureFromFontFile(state(), text)!.width;
    expect(delta('a b c')).toBeCloseTo(6, 9);
    expect(delta('a\tb')).toBeCloseTo(3, 9);
    expect(delta('a b')).toBeCloseTo(0, 9);
  });

  it('does not kern or join across a soft hyphen', () => {
    expect(measureFromFontFile(state(), 'f­i')!.width).toBeCloseTo(designWidth('f') + designWidth('i'), 9);
  });

  it('shapes each script on its own', () => {
    const mixed = measureFromFontFile(state(), 'a(συν)b')!.width;
    expect(mixed).toBeCloseTo(designWidth('a(') + designWidth('συν)') + designWidth('b'), 9);
  });

  it('the font box is the hhea ascender and descender in whole pixels', () => {
    const m = measureFromFontFile(state(), 'Hg')!;
    const { ascender, descender } = hheaMetrics(REGULAR)!;
    expect(m.fontBoundingBoxAscent).toBe(Math.round((ascender * PX) / 1000));
    expect(m.fontBoundingBoxDescent).toBe(Math.round((descender * PX) / 1000));
    expect(m.actualBoundingBoxAscent).toBeGreaterThan(0);
    expect(m.actualBoundingBoxDescent).toBeGreaterThan(0);
  });

  it('kerns with a legacy kern table when the face has no GPOS kerning', () => {
    const fellState = state({ font: `${PX}px "IM Fell English"` });
    const kerned = measureFromFontFile(fellState, 'Verse')!.width;
    expect(kerned).toBeCloseTo(designWidth('Verse', undefined, fell), 9);
    expect(kerned).toBeLessThan(measureFromFontFile({ ...fellState, fontKerning: 'none' }, 'Verse')!.width);
  });
});

describe('every script, both directions (#1943)', () => {
  const ar = (changes: Partial<ContextState> = {}) => state({ font: `${PX}px Amiri`, ...changes });

  it('shapes each word alone: nothing kerns across a space', () => {
    const words = 'To Yvonne, AV';
    const sum = designWidth('To') + designWidth(' ') + designWidth('Yvonne,') + designWidth(' ') + designWidth('AV');
    expect(measureFromFontFile(state(), words)!.width).toBeCloseTo(sum, 9);
  });

  it('text with no letter is shaped with no script, not as Latin', () => {
    // Amiri's Latin kerning narrows a lone parenthesis; a canvas does not
    // apply it to text of no script.
    expect(measureFromFontFile(ar(), '(')!.width).toBeCloseTo(advance(amiri, '('), 9);
    expect(measureFromFontFile(ar(), '4.0')!.width).toBeCloseTo(advance(amiri, '4') * 2 + advance(amiri, '.'), 9);
  });

  it('measures Arabic, joined and right to left', () => {
    const word = measureFromFontFile(ar(), 'كتاب')!.width;
    // Joined forms are not the isolated ones.
    const isolated = [...'كتاب'].reduce((sum, ch) => sum + measureFromFontFile(ar(), ch)!.width, 0);
    expect(word).toBeGreaterThan(0);
    expect(Math.abs(word - isolated)).toBeGreaterThan(0.1);
    expect(measureFromFontFile(ar({ direction: 'rtl' }), 'كتاب')!.width).toBeCloseTo(word, 9);
  });

  it('sets a neutral as the bidi algorithm does', () => {
    const w = (text: string, changes: Partial<ContextState> = {}) => measureFromFontFile(ar(changes), text)!.width;
    // Before the end of a left-to-right text, `!` is left to right: a run
    // of its own. In a right-to-left context it joins the word.
    expect(w('الليلة!')).toBeCloseTo(w('الليلة') + w('!'), 9);
    // `؛` is a right-to-left character of no script (bidi class AL).
    const semicolon = w('شعر؛');
    expect(Math.abs(semicolon - (w('شعر') + w('؛')))).toBeGreaterThan(0.01);
  });

  it('draws numbers left to right inside Arabic text', () => {
    const m = measureFromFontFile(ar(), '١٤٤٨')!;
    const glyphs = [...'١٤٤٨'];
    // The first digit is drawn leftmost: its ink starts the box.
    const first = measureFromFontFile(ar(), glyphs[0]!)!;
    expect(m.actualBoundingBoxLeft).toBeCloseTo(first.actualBoundingBoxLeft, 9);
  });

  it('takes a character from the next face of the font list', () => {
    const stack = state({ font: `${PX}px "EB Garamond", Amiri` });
    expect(measureFromFontFile(stack, 'a كتاب')!.width).toBeCloseTo(designWidth('a') + designWidth(' ') + measureFromFontFile(ar(), 'كتاب')!.width, 9);
  });

  it('sets a line or paragraph separator as a space', () => {
    expect(measureFromFontFile(ar(), 'a\u2028b')!.width).toBeCloseTo(measureFromFontFile(ar(), 'a b')!.width, 9);
  });

  it('measures the ink from the alignment point and the baseline asked for', () => {
    const base = measureFromFontFile(state(), 'Hxg')!;
    const centred = measureFromFontFile(state({ textAlign: 'center' }), 'Hxg')!;
    expect(centred.actualBoundingBoxLeft).toBeCloseTo(base.actualBoundingBoxLeft + base.width / 2, 9);
    expect(centred.actualBoundingBoxRight).toBeCloseTo(base.actualBoundingBoxRight - base.width / 2, 9);
    const rtlStart = measureFromFontFile(state({ direction: 'rtl' }), 'Hxg')!;
    expect(rtlStart.actualBoundingBoxLeft).toBeCloseTo(base.actualBoundingBoxLeft + base.width, 9);
    // The ideographic baseline is the bottom of the font box.
    const low = measureFromFontFile(state({ textBaseline: 'ideographic' }), 'Hxg')!;
    expect(low.fontBoundingBoxDescent).toBe(0);
    expect(low.fontBoundingBoxAscent).toBe(base.fontBoundingBoxAscent + base.fontBoundingBoxDescent);
    expect(low.actualBoundingBoxAscent).toBeCloseTo(base.actualBoundingBoxAscent + base.fontBoundingBoxDescent, 9);
  });

  it('measures a character no face of the list has as the first face\'s .notdef, as the PDF draws it', () => {
    const notdef = (regular as unknown as { getGlyph(id: number): { advanceWidth: number } }).getGlyph(0).advanceWidth * PX / regular.unitsPerEm;
    expect(measureFromFontFile(state(), '中文')!.width).toBeCloseTo(2 * notdef, 9);
  });

  it('leaves to the canvas a face or a setting it does not know', () => {
    expect(measureFromFontFile(state({ font: '14px "Unknown Face"' }), 'abc')).toBeUndefined();
    expect(measureFromFontFile(state({ letterSpacing: '0.1em' }), 'abc')).toBeUndefined();
  });

  it('answers measureText on a context, the canvas for the rest', () => {
    class Context {
      private f = '10px sans-serif';
      get font(): string { return this.f; }
      set font(v: string) { this.f = v; }
      measureText(text: string): { width: number } { return { width: text.length * 1000 }; }
    }
    installFontFileMeasure(Context.prototype, hb);
    const ctx = new Context();
    expect(ctx.measureText('abc').width).toBe(3000);
    ctx.font = `${PX}px "EB Garamond"`;
    expect(ctx.measureText('officers').width).toBeCloseTo(designWidth('officers'), 9);
    ctx.font = '14px "Unknown Face"';
    expect(ctx.measureText('中文').width).toBe(2000);
  });

  it('shapes each run once when ink is read before width, with identical metrics (#2221)', () => {
    for (const sample of ['كِتَابٌ', 'الليلة!', 'كِتَاب ١٤٤٨!', 'Hxg']) {
      const s = sample === 'Hxg' ? state({ textAlign: 'center' }) : ar();
      const widthFirst = measureFromFontFile(s, sample)!;
      const w1 = widthFirst.width;
      const a1 = widthFirst.actualBoundingBoxAscent;
      const d1 = widthFirst.actualBoundingBoxDescent;
      const l1 = widthFirst.actualBoundingBoxLeft;
      const r1 = widthFirst.actualBoundingBoxRight;

      let calls = 0;
      const orig = hb.measure.bind(hb);
      hb.measure = ((...args: Parameters<typeof hb.measure>) => {
        calls++;
        return orig(...args);
      }) as typeof hb.measure;
      try {
        const inkFirst = measureFromFontFile(s, sample)!;
        const a2 = inkFirst.actualBoundingBoxAscent;
        const d2 = inkFirst.actualBoundingBoxDescent;
        const l2 = inkFirst.actualBoundingBoxLeft;
        const r2 = inkFirst.actualBoundingBoxRight;
        const w2 = inkFirst.width;
        expect(w2).toBe(w1);
        expect(a2).toBe(a1);
        expect(d2).toBe(d1);
        expect(l2).toBe(l1);
        expect(r2).toBe(r1);
        if (sample === 'كِتَابٌ' || sample === 'Hxg') expect(calls).toBe(1);
      } finally {
        hb.measure = orig;
      }
    }
  });
});
