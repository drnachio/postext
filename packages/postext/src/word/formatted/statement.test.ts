import { describe, expect, it } from 'vitest';
import { readExportMap } from '../anchors/exportMap.js';
import { editDocx } from '../roundtrip/fixture.test-helper.js';
import { applyDocxEdits } from '../roundtrip/index.js';
import { build, config, documentXml, unzip } from './formatted.test-helper.js';
import { facsimileDocx } from './index.js';

async function print(body: string, mark = '') {
  const markdown = ':::callout{type="card" title="The coast"}\n' + body + '\n:::\n\nAfter.';
  const chapters = [{ id: 'body.md', title: '', markdown }];
  const doc = build(markdown, config({ calloutStyles: [{
    id: 'card', numbering: { label: 'Lemma', placement: 'runIn' }, endMark: mark,
  }] }));
  const bytes = await facsimileDocx({ chapters, docs: [doc], date: '2026-01-01T00:00:00Z' });
  const review = (f: (s: string) => string) => applyDocxEdits(editDocx(bytes, f), { chapters });
  const parts = unzip(bytes);
  const fragments = readExportMap(parts)!.fragments;
  return { doc, fragments, markdown, review, xml: documentXml(parts) };
}

describe('statement source ownership in a Word facsimile (#2650)', () => {
  it('keeps generated anchors at complete source boundaries and omits the generated addresses and tab from the review', async () => {
    const body = 'Inside 🦉';
    const { doc, fragments, markdown, review } = await print(body, '✓');
    const fragment = fragments.find(f => f.text.includes('Lemma'))!;
    const start = markdown.indexOf(body);
    const end = start + body.length;
    const block = doc.pages.flatMap(p => p.columns.flatMap(c => c.blocks)).find(b => b.statementEdges)!;
    expect(block.sourceMap![0]).toBe(start);
    // The last authored unit stays in place. Both generated offsets
    // are after the complete surrogate pair (#2657).
    expect(block.sourceMap!.slice(-4)).toEqual([end - 2, end - 1, end, end]);
    expect(block.statementEdges).toEqual({ lead: 'Lemma\u00a01 (The coast). '.length, tail: 2 });
    expect(fragment.text).toContain(body);
    expect(fragment.range).toEqual([start, end]);
    expect(fragment.map.filter(i => i >= 0)).toEqual(Array.from({ length: body.length }, (_, k) => start + k));
    expect(fragment.map[0]).toBe(-1);
    expect(fragment.map.slice(-2)).toEqual([-1, -1]);
    expect(fragment.atoms ?? []).toEqual([]);
    const revised = review(xml => xml.replace('Lemma', 'Claim').replace('🦉', '🍋').replace('✓', 'x'));
    expect(revised.chapters[0]!.markdown).toBe(markdown.replace('🦉', '🍋'));
    expect(revised.edits.some(e => e.reason === 'generated')).toBe(true);
  });

  it.each(['~~~\nInside.\n~~~', '## Inside.'])('holds the isolated sign after %s at the end of the measure', async body => {
    const { xml, fragments, review, markdown } = await print(body, 'x');
    const sign = fragments.find(f => f.text === 'x')!;
    expect(sign.target.kind).toBe('generated');
    expect(sign.map).toEqual([-1]);
    const at = xml.indexOf('>x</w:t>');
    expect(at).toBeGreaterThan(0);
    const paragraph = xml.slice(xml.lastIndexOf('<w:p>', at), at);
    expect(paragraph).toContain('<w:jc w:val="right"/>');
    expect(paragraph).not.toContain('<w:tab/>');
    const revised = review(word => word.replace('>x</w:t>', '>k</w:t>'));
    expect(revised.chapters[0]!.markdown).toBe(markdown);
    expect(revised.edits.some(e => e.reason === 'generated')).toBe(true);
  });

  it('reports a detached label and leaves the following list editable', async () => {
    const { fragments, markdown, review } = await print('- Inside.\n- Next.');
    const label = fragments.find(f => f.text.includes('Lemma'))!;
    expect(label.target.kind).toBe('generated');
    expect(label.map.every(n => n === -1)).toBe(true);
    const result = review(xml => xml.replace('Lemma', 'Claim').replace('Inside.', 'Within.'));
    expect(result.chapters[0]!.markdown).toBe(markdown.replace('Inside.', 'Within.'));
    expect(result.edits.some(e => e.reason === 'generated')).toBe(true);
  });
});
