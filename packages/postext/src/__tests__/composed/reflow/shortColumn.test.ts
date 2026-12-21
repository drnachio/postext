// The last unit in reading order is not always at the bottom of the
// tallest column. White space below a short column stays inside it.
import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../../pipeline/build.js';
import { createMeasurementCache } from '../../../measure/index.js';
import type { PostextConfig } from '../../../index.js';
import { installSizedStub } from '../../vertical/stub.js';

installSizedStub();

const px = (value: number) => ({ value, unit: 'px' as const });
const lake = [3, 5, 2, 6, 2, 4, 7];

function story(columns: number, rows: number, paragraphs: number[], repeat = false, padding = 0, mark = false) {
  let i = 0;
  const text = paragraphs.map(n => Array.from({ length: n }, () => 'Lake ' + (++i)).join('  \n')).join('\n\n');
  const slot = {
    flow: true, columns, width: px(902), columnGap: px(18),
    placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { x: px(50), y: px(90) } },
  };
  const doc = buildDocument({ markdown: '::::page{template=p}\n' + text + '\n::::' }, {
    page: { width: px(1220), height: px(1900) }, layout: { layoutType: 'single' },
    bodyText: { fontFamily: 'Test Serif', fontSize: px(29), lineHeight: px(42), firstLineIndent: px(0),
      textAlign: 'left', hyphenation: { enabled: false } },
    pageTemplates: [
      { id: 'p', area: 'trim', frames: [
        { ...slot, name: 'middle', height: px(rows * 42 + 2 * padding),
          padding: { left: px(0), right: px(0), top: px(padding), bottom: px(padding) },
          overflow: { continueIn: repeat ? 'next-page' : 'template:q', mark } },
      ] },
      { id: 'q', area: 'trim', frames: [{ ...slot, name: 'end', height: px(1450) }] },
    ],
  } as PostextConfig, createMeasurementCache());
  const pages = doc.pages.filter(p => p.composed).map(p => {
    const frame = p.composed!.frames[0]!;
    const lines = frame.blockIds.flatMap(id => p.floats?.find(b => b.id === id)?.lines ?? []);
    return { frame, lines };
  });
  expect(pages.flatMap(p => p.lines.map(l => l.text.trim()))).toEqual(Array.from({ length: i }, (_, j) => 'Lake ' + (j + 1)));
  expect(pages.map(p => p.frame.overflowPx ?? 0)).toEqual(pages.map(() => 0));
  expect(pages.map(p => p.frame.scale)).toEqual(pages.map(() => 1));
  expect(pages[0]!.frame.continuesTo).toBe(pages[1]!.frame.id);
  expect(pages[1]!.frame.continuedFrom).toBe(pages[0]!.frame.id);
  return pages.map(p => p.lines.length);
}

describe('a continuation after uneven columns (#2517)', () => {
  it('keeps all legal rows without losing the two-line minimum', () => {
    expect(story(2, 4, [9])).toEqual([7, 2]);
  });

  it('fills three columns on the first sheet', () => {
    expect(story(3, 4, [14])).toEqual([12, 2]);
  });

  it('does not leave four columns empty when there is room for fifteen lines', () => {
    expect(story(4, 4, [17])).toEqual([15, 2]);
  });

  it('avoids a blank first sheet and phantom overset on the repeat', () => {
    expect(story(4, 5, lake, true)).toEqual([18, 11]);
  });

  it('keeps actual padding below the tallest column', () => {
    expect(story(3, 5, lake, false, 27)).toEqual([14, 15]);
  });

  it('preserves room for the continuation mark', () => {
    expect(story(3, 6, lake, false, 0, true)).toEqual([14, 15]);
  });

  it('fits a magazine article and still sends two lines on', () => {
    expect(story(3, 20, [2, 6, 5, 8, 6, 5, 8, 6, 5, 8])).toEqual([57, 2]);
  });
});
