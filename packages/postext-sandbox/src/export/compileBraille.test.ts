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
    expect(new TextDecoder().decode(out.bytes)).toContain('<pef ');
  });
});
