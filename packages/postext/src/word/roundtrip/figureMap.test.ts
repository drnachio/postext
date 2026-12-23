// @ts-expect-error -- Node is available only in the test runner.
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { editDocx } from './fixture.test-helper.js';
import { applyDocxEdits } from './index.js';
import type { Resource } from '../../types.js';

const dir = new URL('../../../../../rust/migration/openers/', import.meta.url);
const cases = JSON.parse(readFileSync(new URL('figure-words.json', dir), 'utf8')) as
  Record<string, { markdown: string; position: 'paragraph' | 'here' }>;
function source(name: string) {
  const { markdown, position } = cases[name]!;
  const resources: Resource[] = [{
    id: 'lamp', kind: 'bitmap', typeId: 'figure', createdAt: 0, updatedAt: 0,
    bitmap: { fileId: 'lamp.png', format: 'png', width: 200, height: 64 },
    caption: 'Catalog entry.', note: 'Catalog note.', altText: 'Brass lantern', placement: { position },
  }];
  return { chapters: [{ id: 'body.md', title: '', markdown }], resources };
}

function file(name: string) {
  return new Uint8Array(readFileSync(new URL(`preview/figure-${name}.docx`, dir)));
}

describe('figure review maps predating chapter ownership (#2643)', () => {
  it.each([['late', 'river'], ['same', 'entry']] as const)('protects the old %s facsimile', (name, word) => {
    const bytes = file(name);
    const current = source(name);
    expect(applyDocxEdits(bytes, current).edits).toEqual([]);
    const revised = editDocx(bytes, body => body.replace(word, 'ocean').replace('After.', 'Later.'));
    const written = current.chapters[0]!.markdown;
    for (const markdown of [written, written.replace(/:::figure\{[\s\S]*?\n:::/, 'Picture.')]) {
      const review = applyDocxEdits(revised, { ...current, chapters: [{ ...current.chapters[0]!, markdown }] });
      expect(review.chapters[0]!.markdown).toBe(markdown.replace('After.', 'Later.'));
      expect(review.resources ?? current.resources).toEqual(current.resources);
      expect(review.edits).toContainEqual(expect.objectContaining({
        status: 'rejected', reason: 'ambiguous-figure-map', resourceId: 'lamp', field: 'caption', start: 0, end: 0,
      }));
    }
  });

  it.each(['record', 'port'])('compares both readings of a catalog entry with %s', second => {
    const bytes = editDocx(file('catalog'), body => body.replace('entry', 'record').replace('entry', second));
    const current = source('early');
    const review = applyDocxEdits(bytes, current);
    expect(review.chapters).toEqual(current.chapters);
    if (second === 'record') {
      expect(review.edits).toHaveLength(1);
      expect(review.changed).toBe(true);
      expect(review.resources![0]!.caption).toBe('Catalog record.');
    } else {
      expect(review.edits).toHaveLength(2);
      expect(review.edits.every(e => e.status === 'conflict' && e.reason === 'figure-copies')).toBe(true);
      expect(review.changed).toBe(false);
      expect(review.resources ?? current.resources).toEqual(current.resources);
    }
  });
});
