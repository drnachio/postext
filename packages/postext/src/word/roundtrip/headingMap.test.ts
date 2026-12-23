// @ts-expect-error -- Node is available only in the test runner. The package omits @types/node.
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { ambiguousHeading, buildBlocks } from './blocks.js';
import { editDocx } from './fixture.test-helper.js';
import { applyDocxEdits } from './index.js';
import type { MapFragment } from '../anchors/types.js';

// The actual preview output. No reconstructed text or recalculated map.
const dir = new URL('../../../../../rust/migration/openers/', import.meta.url);
const preview = new Uint8Array(readFileSync(new URL('preview/facsimile.docx', dir)));
const { markdown } = JSON.parse(readFileSync(new URL('publication.json', dir), 'utf8')) as { markdown: string };
const chapters = [{ id: 'body.md', title: '', markdown }];

function row(text: string, map: number[], part = 0, role = 'heading1'): MapFragment {
  return { id: String(part), block: 'c0:b0', target: { kind: 'markdown', chapter: 0 },
    text, map, part, role, range: [0, 100] };
}

describe('reviews of legacy designed facsimiles (#2629)', () => {
  it('recognises overlapping claims only across distinct heading rows', () => {
    const guard = (...parts: MapFragment[]) => ambiguousHeading(buildBlocks(parts, new Map())[0]!);
    expect(guard(row('a\nb', [0, -1, 0]))).toBe(true);
    expect(guard(row('ab', [3, 4]), row('bc', [4, 5], 1))).toBe(true);
    expect(guard(row('aa', [0, 0]))).toBe(false);
    expect(guard(row('ab', [3, 4]), row('cd', [5, 6], 1))).toBe(false);
    expect(guard(row('cd', [5, 6]), row('ab', [3, 4], 1))).toBe(false);
    expect(guard(row('a\nb', [0, -1, 0], 0, 'body'))).toBe(false);
  });

  it('accepts a round trip without edits', () => {
    const same = applyDocxEdits(preview, { chapters });
    expect(same.changed).toBe(false);
    expect(same.edits).toEqual([]);
  });

  it.each(['Navigation', 'Cape Verde', 'First light'])('protects the title under edits to %s', (value) => {
    const changed = editDocx(preview, xml => xml.replace(value, 'São Vicente').replace('Study the diagram.', 'Study the map.'));
    const review = applyDocxEdits(changed, { chapters });
    expect(review.chapters[0]?.markdown).toBe(markdown.replace('Study the diagram.', 'Study the map.'));
    expect(review.edits).toContainEqual(expect.objectContaining({ status: 'rejected', reason: 'ambiguous-heading-map' }));
  });

  it('still protects an edited label when an overlapping bookmark is gone', () => {
    const changed = editDocx(preview, xml => xml.replace('_ptx_0', '_gone_0').replace('Navigation', 'Orienteering'));
    const review = applyDocxEdits(changed, { chapters });
    expect(review.chapters[0]?.markdown).toBe(markdown);
    expect(review.edits).toContainEqual(expect.objectContaining({ status: 'rejected', reason: 'ambiguous-heading-map' }));
  });
});
