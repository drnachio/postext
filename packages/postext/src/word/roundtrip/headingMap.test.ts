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
describe('field boundaries in a released Word facsimile', () => {
  const file = new Uint8Array(readFileSync(new URL('preview/original.docx', dir)));
  it.each([
    ['A Cape Verde', 'A Cape Verde'],
    ['🌊 Cape Verde', '🌊 Cape Verde'],
    ['Cape "Verde"', 'Cape “Verde”'],
    ['"Cape Verde"', '“Cape Verde”'],
    ['First light', 'First light'],
    ['', ''],
  ])('keeps edits to the lead inside its own quotes (%s)', (returned, expected) => {
    const changed = editDocx(file, xml => xml.replace('Cape Verde', returned).replace('First light', 'Nightfall'));
    const review = applyDocxEdits(changed, { chapters });
    expect(review.chapters[0]?.markdown).toBe(markdown.replace('Cape Verde', expected).replace('First light', 'Nightfall'));
    expect(review.edits.every(e => e.status === 'applied')).toBe(true);
  });

  it.each(['Cape }', 'Cape</w:t><w:br/><w:t>Verde'])('rejects an unsafe property (%s) and keeps the body edit', (lead) => {
    const changed = editDocx(file, xml => xml.replace('Cape Verde', lead).replace('Study the diagram.', 'Study the map.'));
    const review = applyDocxEdits(changed, { chapters });
    expect(review.chapters[0]?.markdown).toBe(markdown.replace('Study the diagram.', 'Study the map.'));
    expect(review.edits).toContainEqual(expect.objectContaining({ status: 'rejected', reason: 'heading-attribute' }));
  });

  it('keeps the ID and lead when the title text alone is removed', () => {
    const changed = editDocx(file, xml => xml.replace('First light', ''));
    expect(applyDocxEdits(changed, { chapters }).chapters[0]?.markdown).toBe(markdown.replace('First light', ''));
  });
});
it('requires the same property and quoting after concurrent changes to the chapter', () => {
  const file = new Uint8Array(readFileSync(new URL('preview/original.docx', dir)));
  const changed = editDocx(file, xml => xml.replace('Cape Verde', "Cape d'Verde"));
  for (const prop of ["lead='Cape Verde'", 'credit="Cape Verde"', 'Cape Verde']) {
    const local = markdown.replace('lead="Cape Verde"', prop);
    const review = applyDocxEdits(changed, { chapters: [{ id: 'body.md', markdown: local }] });
    expect(review.chapters[0]?.markdown).toBe(local);
    expect(review.edits.some(e => e.status === 'conflict')).toBe(true);
  }
  const local = markdown.replace('First light', 'Another 🌊');
  const review = applyDocxEdits(changed, { chapters: [{ id: 'body.md', markdown: local }] });
  expect(review.chapters[0]?.markdown).toBe(local.replace('Cape Verde', "Cape d'Verde"));
});

describe('multiple prints of one heading attribute in a logical story', () => {
  const archive = new Uint8Array(readFileSync(new URL('preview/repeated.docx', dir)));
  function revise(a: string, b: string, current = markdown) {
    const changed = editDocx(archive, xml => xml.replace('Cape Verde', 'reserved text')
      .replace('Cape Verde', b).replace('reserved text', a).replace('Study the diagram.', 'Study the map.'));
    return applyDocxEdits(changed, { chapters: [{ ...chapters[0]!, markdown: current }] });
  }

  it.each([
    ['Cabo Verde', 'Cape Verde'], ['Cape Verde', 'Cabo Verde'], ['Cabo Verde', 'Cabo Verde'],
    ['🌊 Cape Verde', '🌊 Cape Verde'], ['', ''],
  ])('merges %j and %j once', (a, b) => {
    const review = revise(a, b);
    const value = a === 'Cape Verde' ? b : a;
    expect(review.chapters[0]?.markdown).toBe(markdown.replace('diagram', 'map').replace('Cape Verde', value));
    expect(review.edits.map(e => e.status)).toEqual(['applied', 'applied']);
  });

  it.each([
    ['A Cape Verde', 'B Cape Verde'], ['B Cape Verde', 'A Cape Verde'],
    ['Cabo Verde', 'Cape Cod'], ['', 'New'], ['Cape }', 'Cabo Verde'],
  ])('keeps competing returns %j and %j out of the source', (a, b) => {
    for (const local of [markdown, markdown.replace('Cape Verde', 'Santiago')]) {
      const review = revise(a, b, local);
      expect(review.chapters[0]?.markdown).toBe(local.replace('diagram', 'map'));
      expect(review.edits.filter(e => e.status === 'conflict')).toEqual([a, b].map(after => ({
        chapter: 'body.md', start: 68, end: 78, before: 'Cape Verde', after,
        kind: 'text', status: 'conflict', reason: 'heading-copies',
      })));
    }
  });

  it('still checks local ownership after coalescing two equal readings', () => {
    const local = markdown.replace('lead=', 'region=');
    const review = revise('Cabo Verde', 'Cabo Verde', local);
    expect(review.chapters[0]?.markdown).toBe(local.replace('diagram', 'map'));
    expect(review.edits.filter(e => e.reason === 'changed-since-export')).toHaveLength(1);
  });
});

describe('hidden titles in Word review (#2633)', () => {
  const file = new Uint8Array(readFileSync(new URL('preview/hidden.docx', dir)));
  const source = markdown.replace('lantern"}', 'lantern" hidden="true"}');
  const input = { chapters: [{ id: 'body.md', title: '', markdown: source }] };
  const start = '<w:bookmarkStart w:id="4" w:name="_ptx_1"/>';
  const end = '<w:bookmarkEnd w:id="4"/>';

  it.each(['🌊 Dawn', 'Dusk', '', 'First light'])('reads mapped hidden text as "%s"', value => {
    const changed = editDocx(file, xml => xml.replace('First light', value));
    const review = applyDocxEdits(changed, input);
    expect(review.chapters[0]?.markdown).toBe(source.replace('First light', value));
    expect(review.changed).toBe(value !== 'First light');
  });

  it('keeps stray hidden runs out of both adjacent source fields', () => {
    const extra = '<w:r><w:rPr><w:vanish/></w:rPr><w:t>Outside</w:t></w:r>';
    const changed = editDocx(file, xml => xml.replace(start, extra + start).replace(end, end + extra));
    const review = applyDocxEdits(changed, input);
    expect(review.chapters[0]?.markdown).toBe(source);
    expect(review.edits).toEqual([]);
  });

  it('preserves a lost hidden title while applying a body edit', () => {
    const changed = editDocx(file, xml => (xml.slice(0, xml.indexOf(start)) +
      xml.slice(xml.indexOf(end) + end.length)).replace('Study the diagram.', 'Study the map.'));
    const review = applyDocxEdits(changed, input);
    expect(review.chapters[0]?.markdown).toBe(source.replace('diagram', 'map'));
    expect(review.edits).toHaveLength(1);
  });
});
