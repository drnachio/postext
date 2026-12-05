import { beforeAll, describe, expect, it } from 'vitest';
import { installStubMeasure } from '../../comics/lettering/__tests__/stubMeasure.js';
import { caretRect } from '../../geometry/rangeGeometry.js';
import type { PostextConfig, Resource } from '../../types.js';
import { build, expectCaretsInOrder, stopAt } from './kit.js';

// #1788: every offset has a caret on a comic page too. The text of such a
// page is its lettering: an offset in the page's own syntax (the split,
// a panel, a speaker's name) goes to the lettering nearest it.

beforeAll(() => installStubMeasure());

const resources: Resource[] = [{
  id: 'room', typeId: 'figure', kind: 'bitmap', createdAt: 0, updatedAt: 0,
  bitmap: { fileId: 'file-room', format: 'png', width: 1600, height: 1000 },
  anchors: [
    { id: 'ana', x: 0.3, y: 0.62, head: { x: 0.3, y: 0.52 } },
    { id: 'ben', x: 0.7, y: 0.64, head: { x: 0.7, y: 0.54 } },
  ],
} as Resource];

const FIRST = 'Did you hear that?';
const LAST = 'It is nothing.';
const markdown = `:::page{split="*"}
::panel{art=room}
ana: ${FIRST}
ben: ${LAST}
:::
`;
const config: PostextConfig = { page: { sizePreset: '17x24' }, locale: 'en' };

describe('the editing layout on a comic page', () => {
  it('every offset has a caret, none going back on its line', () => {
    const doc = build(markdown, config, true, resources);
    expect(doc.pages.some((p) => p.comic)).toBe(true);
    expectCaretsInOrder(doc, 0, markdown.length, 1);
  });

  it('an offset in the page syntax is at the nearer end of the lettering nearest it', () => {
    const doc = build(markdown, config, true, resources);
    const first = markdown.indexOf(FIRST);
    const last = markdown.indexOf(LAST);
    expect(caretRect(doc, 0)).toEqual(caretRect(doc, first));
    expect(caretRect(doc, markdown.length)).toEqual(caretRect(doc, last + LAST.length));
    expect(stopAt(doc, last + LAST.length).caret.blockId).toBe(stopAt(doc, last).caret.blockId);
    expect(stopAt(doc, first).caret.blockId).not.toBe(stopAt(doc, last).caret.blockId);
  });
});
