// A formula's reading with the book's settings (#1978): MathML, alt text,
// speech and braille, from the real maths and speech engines.
import { describe, expect, it } from 'vitest';
import { readFormula, readingKey, type ReadingSettings } from './readFormula.js';

const EN: ReadingSettings = { altText: 'speech', locale: 'en', style: 'clearspeak', brailleCode: 'ueb', brailleMath: 'nemeth' };

describe('readFormula', () => {
  it('gives the MathML, the spoken alt text and the Nemeth cells between UEB switch indicators', async () => {
    const r = await readFormula('\\frac{a}{b}', false, EN);
    expect(r.mathml).toMatch(/^<math[\s\S]*<mfrac>/);
    expect(r.speech).toEqual({ status: 'ok', text: 'a over b', locale: 'en' });
    expect(r.altText).toBe('a over b');
    expect(r.braille?.code).toBe('nemeth');
    // ⠸⠩ … ⠸⠱: UEB's Nemeth opening and closing indicators.
    expect(r.braille?.cells.startsWith('⠸⠩⠀')).toBe(true);
    expect(r.braille?.cells.endsWith('⠀⠸⠱')).toBe(true);
  }, 60_000);

  it('names by TeX, or by nothing, as math.altText says, and still reads aloud', async () => {
    const tex = await readFormula('x^2', false, { ...EN, altText: 'tex' });
    expect(tex.altText).toBe('x^2');
    expect(tex.speech).toMatchObject({ status: 'ok', text: 'x squared' });
    const none = await readFormula('x^2', false, { ...EN, altText: 'none' });
    expect(none.altText).toBe('');
  }, 60_000);

  it('expands the book macros before reading', async () => {
    const r = await readFormula('\\sq{y}', false, { ...EN, macros: { sq: '#1^2' } });
    expect(r.speech).toMatchObject({ status: 'ok', text: 'y squared' });
    expect(r.altText).toBe('y squared');
    expect(r.unknownMacros).toEqual([]);
  }, 60_000);

  it('says when the engine does not speak the language, and writes TeX braille with latex', async () => {
    const r = await readFormula('x+1', false, { ...EN, locale: 'ja', brailleCode: 'es', brailleMath: 'latex' });
    expect(r.speech).toEqual({ status: 'unavailable', locale: 'ja' });
    expect(r.altText).toBe('x+1');
    expect(r.braille?.code).toBe('latex');
    expect(r.braille?.cells.length).toBeGreaterThan(0);
  }, 60_000);

  it('reports a formula that does not parse', async () => {
    const r = await readFormula('\\frac{a', false, EN);
    expect(r.mathml).toBeNull();
    expect(r.error).toBeTruthy();
    expect(r.braille).toBeNull();
  }, 60_000);

  it('keys a reading on the formula and every setting it reads', () => {
    expect(readingKey('x', false, EN)).not.toBe(readingKey('x', true, EN));
    expect(readingKey('x', false, EN)).not.toBe(readingKey('x', false, { ...EN, style: 'mathspeak' }));
    expect(readingKey('x', false, EN)).toBe(readingKey('x', false, { ...EN }));
  });
});
