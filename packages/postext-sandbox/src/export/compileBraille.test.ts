import { describe, expect, it } from 'vitest';
import { compileBraille } from './compileBraille.js';

const chapters = [{ id: 'c1', markdown: '# One\n\nThe cat and the dog.' }];

describe('compileBraille (#1977)', () => {
  it('writes the book as a BRF of its braille settings', async () => {
    const out = await compileBraille({
      chapters, config: { braille: { cellsPerLine: 30, linesPerPage: 10, grade: 2 } }, resources: [], locale: 'en', title: 'Book', format: 'brf', baseName: 'book',
    });
    expect(out.fileName).toBe('book.brf');
    expect(out.mime).toBe('text/plain;charset=us-ascii');
    const text = new TextDecoder().decode(out.bytes);
    expect(text).toContain(',! CAT & ! DOG4');
    for (const line of text.split(/\r\n|\f/)) expect(line.length).toBeLessThanOrEqual(30);
    expect(out.pages).toBeGreaterThan(0);
  });
  it('writes a PEF when asked', async () => {
    const out = await compileBraille({ chapters, config: {}, resources: [], locale: 'en', title: 'Book', format: 'pef', baseName: 'book' });
    expect(out.fileName).toBe('book.pef');
    expect(out.mime).toBe('application/x-pef+xml');
    const xml = new TextDecoder().decode(out.bytes);
    expect(xml).toContain('<pef ');
    expect(xml).toMatch(/<dc:date>\d{4}-\d\d-\d\d<\/dc:date>/);
    expect(out.pages).toBeGreaterThan(0);
    expect(xml.match(/<page>/g)).toHaveLength(out.pages);
    expect(out.warnings).toEqual([]);
  });
  it('keeps the warnings of the requested edition for both downloads', async () => {
    const input = {
      chapters, config: { braille: { grade: 2 as const } }, resources: [],
      locale: 'es', title: 'Libro', baseName: 'book',
    };
    const brf = await compileBraille({ ...input, format: 'brf' });
    const pef = await compileBraille({ ...input, format: 'pef' });
    expect(pef.warnings.length).toBeGreaterThan(0);
    expect(pef.warnings).toEqual(brf.warnings);
    expect(pef.pages).toBe(brf.pages);
  });
});
