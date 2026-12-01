import { describe, expect, it } from 'vitest';
import { DEFAULT_PDF_GENERATION_CONFIG, type PostextConfig } from 'postext';
import { bookSignature, type SignedBook } from './bookSignature.js';

// The fingerprint of a book is of what it says, not of how its design is
// spelt: a default written out (as the book on screen may have it after
// an edit) is the same book as with it left out (as it is kept and read
// back after a reload).

const book = (config: PostextConfig, markdown = 'Texto'): SignedBook => ({
  chapters: [{ id: 'c1', title: 'Uno', markdown }],
  activeChapterId: 'c1',
  markdown,
  config,
  resources: [],
});

describe('bookSignature', () => {
  it('does not count a default spelt out as a change', async () => {
    const spelt = { pdfGeneration: { colorSpace: DEFAULT_PDF_GENERATION_CONFIG.colorSpace } } as PostextConfig;
    expect(await bookSignature(book(spelt))).toBe(await bookSignature(book({} as PostextConfig)));
  });

  it('counts the text and a design that is not the default', async () => {
    const base = await bookSignature(book({} as PostextConfig));
    expect(await bookSignature(book({} as PostextConfig, 'Texto cambiado'))).not.toBe(base);
    const other = DEFAULT_PDF_GENERATION_CONFIG.colorSpace === 'cmyk' ? 'rgb' : 'cmyk';
    expect(await bookSignature(book({ pdfGeneration: { colorSpace: other } } as PostextConfig))).not.toBe(base);
  });
});
