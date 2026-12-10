import { describe, expect, it } from 'vitest';
import type { Resource, VDTDocument } from 'postext';
import { decodeRanking, documentResourceIds, ELSEWHERE, IN_DOCUMENT, ON_SCREEN } from './decodeOrder.js';

const block = (id: string) => ({ resourceBlock: { resource: { id } } });
/** Three pages: `p0` in a column, `p1` as a float, nothing on the third. */
const doc = {
  pages: [
    { columns: [{ blocks: [block('p0'), {}] }] },
    { columns: [{ blocks: [] }], floats: [block('p1')] },
    { columns: [] },
  ],
} as unknown as VDTDocument;
const r = (id: string) => ({ id }) as Resource;

describe('decodeRanking (#1933)', () => {
  it('ranks the pages on screen first, then the document, then the rest of the book', () => {
    const rank = decodeRanking(doc, new Set([1]));
    expect([rank(r('p1')), rank(r('p0')), rank(r('other'))]).toEqual([ON_SCREEN, IN_DOCUMENT, ELSEWHERE]);
    expect(decodeRanking(doc, new Set([0, 1]))(r('p0'))).toBe(ON_SCREEN);
  });

  it('ranks every picture the same before a document is laid out, and keeps a document\'s ids', () => {
    expect(decodeRanking(null, new Set([0]))(r('p0'))).toBe(ELSEWHERE);
    expect(documentResourceIds(doc)).toBe(documentResourceIds(doc));
    expect([...documentResourceIds(doc)]).toEqual(['p0', 'p1']);
  });
});
