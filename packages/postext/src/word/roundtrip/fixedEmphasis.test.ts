// @ts-expect-error -- Node is available only in the test runner. The package omits @types/node.
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import type { PostextConfig } from '../../index.js';
import { readExportMap } from '../anchors/exportMap.js';
import { build, config, unzip } from '../formatted/formatted.test-helper.js';
import { facsimileDocx } from '../formatted/index.js';
import { editDocx } from './fixture.test-helper.js';
import { applyDocxEdits } from './index.js';

const dir = new URL('../../../../../rust/migration/openers/', import.meta.url);
const cases = JSON.parse(readFileSync(new URL('word-proofs.json', dir), 'utf8')) as
  Record<string, { markdown: string; config: PostextConfig }>;

function fixture(key: string) {
  const { markdown, config: options } = cases[key]!;
  const chapters = [{ id: 'body.md', title: '', markdown }];
  const review = (file: Uint8Array, replace?: (xml: string) => string) =>
    applyDocxEdits(replace ? editDocx(file, replace) : file, { chapters });
  const print = () => facsimileDocx({
    chapters, docs: [build(markdown, config(options))], date: '2026-01-01T00:00:00Z',
  });
  return { markdown, print, review };
}

function word(xml: string, value: string, update: (run: string) => string) {
  const at = xml.indexOf('>' + value + '</w:t>');
  expect(at).toBeGreaterThan(0);
  const a = xml.lastIndexOf('<w:r>', at);
  const before = xml.slice(a, at);
  expect(before).not.toContain('</w:r>');
  const after = update(before);
  expect(after).not.toEqual(before);
  return xml.slice(0, a) + after + xml.slice(at);
}

describe('authored emphasis in a fixed Word return (#2663)', () => {
  it.each(['italic', 'italicBody', 'italicBox', 'colorBody', 'boldBody', 'overlineBody', 'link',
    'slantedList', 'slantedQuote'])('keeps %s markup through an independent edit', async key => {
    const { print, review, markdown } = fixture(key);
    const bytes = await print();
    expect(review(bytes).edits).toEqual([]);
    const revised = review(bytes, xml => xml.replace('After.', 'Later.'));
    expect(revised.chapters[0]!.markdown).toBe(markdown.replace('After.', 'Later.'));
    expect(revised.edits.map(e => e.kind)).toEqual(['text']);
    const map = readExportMap(unzip(bytes))!;
    const flags = map.fragments.flatMap(f => f.formats ?? []).filter(f => f.sourceItalic === true);
    expect(flags.length).toBeGreaterThan(0);
    if (key !== 'italicBody') expect(flags.some(f => !f.flags.includes('i'))).toBe(true);
  });

  it('can remove an ordinary emitted italic without changing bold', async () => {
    const { print, review, markdown } = fixture('italicBody');
    const bytes = await print();
    const revised = review(bytes, xml => word(xml, 'Both', r => r.replace('<w:i/><w:iCs/>', '')));
    expect(revised.chapters[0]!.markdown).toBe(markdown.replace('***Both***', '**Both**'));
    expect(revised.edits.map(e => e.kind)).toEqual(['format']);
  });

  it('preserves an earlier upright italic while applying a replacement within it', () => {
    const { review, markdown } = fixture('italicBox');
    const bytes = new Uint8Array(readFileSync(new URL('preview/italic-box.docx', dir)));
    expect(review(bytes).edits).toEqual([]);
    const revised = review(bytes, xml => xml.replace('coast', 'shore'));
    expect(revised.chapters[0]!.markdown).toBe(markdown.replace('coast', 'shore'));
    expect(revised.edits.map(e => e.kind)).toEqual(['text']);
    const off = review(bytes, xml => word(xml, 'Both', r => r.replace('</w:rPr>', '<w:i w:val="0"/></w:rPr>')));
    expect(off.chapters[0]!.markdown).toBe(markdown.replace('***Both***', '**Both**'));
  });

  it('ignores a slanted face flattened into a named link style on save', () => {
    const { review } = fixture('link');
    const bytes = new Uint8Array(readFileSync(new URL('preview/italic-link.docx', dir)));
    const revised = review(bytes, xml => word(xml, 'the', r =>
      r.replace('<w:rStyle w:val="PostextFaceS"/>', '<w:rStyle w:val="Style9"/><w:i/><w:iCs/>')));
    expect(revised.edits).toEqual([]);
  });
});
