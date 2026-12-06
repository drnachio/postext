import { describe, expect, it } from 'vitest';
import { buildDocument, createMeasurementCache, type PostextConfig, type VDTDocument } from 'postext';
import { mirrorOf, mirrorRange } from '../edit/mirror.js';

// #1818: with the caret among the letters of a chip, or of a word of an
// exercise's bank, the input surface holds the words in the box.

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

const mm = (value: number) => ({ value, unit: 'mm' as const });
const config: PostextConfig = {
  page: { width: mm(148), height: mm(210), margins: { top: mm(15), bottom: mm(15), left: mm(15), right: mm(15) } },
  layout: { layoutType: 'single' },
  bodyText: { hyphenation: { enabled: false } },
};
const laid = (markdown: string): VDTDocument => buildDocument({ markdown, editing: true }, config, createMeasurementCache());
const at = (focus: number, anchor = focus) => ({ anchor, focus, affinity: 'downstream' as const });

describe('the mirror among the letters of a chip', () => {
  const md = 'One :chip[allow *it*]{style="key"} two.\n';
  const doc = laid(md);
  const a = md.indexOf('allow');

  it('holds the chip\'s words and the caret among them', () => {
    const m = mirrorOf(doc, md, at(a + 2));
    expect(m.text).toBe('allow it');
    expect(m).toMatchObject({ start: 2, end: 2, from: a });
    expect(mirrorOf(doc, md, at(a))).toMatchObject({ text: 'allow it', start: 0 });
    expect(mirrorOf(doc, md, at(md.indexOf('it*') + 2))).toMatchObject({ text: 'allow it', start: 8 });
  });

  it('a selection among the letters is a range of the words', () => {
    expect(mirrorOf(doc, md, at(a + 4, a + 1))).toMatchObject({ start: 1, end: 4 });
  });

  it('a range of the words is a range of the Markdown inside the brackets', () => {
    const m = mirrorOf(doc, md, at(a + 2));
    expect(mirrorRange(m, { start: 1, end: 3 })).toEqual({ start: a + 1, end: a + 3 });
    expect(mirrorRange(m, { start: 6, end: 8 })).toEqual({ start: md.indexOf('it*'), end: md.indexOf('it*') + 2 });
  });

  it('before the box and after it the mirror is the paragraph', () => {
    expect(mirrorOf(doc, md, at(md.indexOf(':chip'))).text).toContain('One ');
    expect(mirrorOf(doc, md, at(md.indexOf(' two'))).text).toContain(' two.');
  });
});

describe('the mirror in a word of a bank', () => {
  const md = ':::exercise{bank}\nComplete the sentence.\n\n1. The roots take in [[water]].\n\n::bank[stone | wind]\n:::\n';
  const doc = laid(md);

  it('holds the word and the caret in it', () => {
    const w = md.indexOf('wind');
    expect(mirrorOf(doc, md, at(w + 2))).toMatchObject({ text: 'wind', start: 2, end: 2, from: w, to: w + 4 });
    const s = md.indexOf('stone');
    expect(mirrorOf(doc, md, at(s + 5))).toMatchObject({ text: 'stone', start: 5 });
  });
});
