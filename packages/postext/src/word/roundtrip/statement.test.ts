// @ts-expect-error -- Node is available only in the test runner.
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { buildFixture, editDocx, plainOf } from './fixture.test-helper.js';
import { applyDocxEdits } from './index.js';

const dir = new URL('../../../../../rust/migration/openers/', import.meta.url);
const inputs = JSON.parse(readFileSync(new URL('word-tabs.json', dir), 'utf8')) as Record<string, { markdown: string }>;
const current = (markdown: string) => ({ chapters: [{ id: 'body.md', title: '', markdown }] });

describe('reviewing painted statement anchors (#2650)', () => {
  it.each([
    ['run', 'Lemma\u00a01', 'Inside', 'Within'],
    ['runList', 'Lemma\u00a01', 'Inside', 'Within'],
    ['markEmoji', '✓', '🦉', '🍋'],
    ['runProof', 'Proof', 'Inside', 'Within'],
  ] as const)('protects the old %s label and keeps an independent correction', (key, label, old, word) => {
    const bytes = new Uint8Array(readFileSync(new URL('preview/statement-' + key + '.docx', dir)));
    const source = inputs[key]!.markdown;
    expect(applyDocxEdits(bytes, current(source)).edits).toEqual([]);
    for (const typed of ['', 'New', 'New ' + label, label + '!']) {
      const file = editDocx(bytes, body => body.replace(`>${label}<`, `>${typed}<`));
      const result = applyDocxEdits(file, current(source));
      expect(result.chapters[0]!.markdown).toBe(source);
      expect(result.edits.length).toBeGreaterThan(0);
      expect(result.edits.every(e => e.status === 'rejected' && e.reason === 'generated')).toBe(true);
    }
    const live = 'Before 🐚.\n\n' + source;
    const returned = editDocx(bytes, body => body.replace(`>${label}<`, '>Changed<').replace(old, word));
    const result = applyDocxEdits(returned, current(live));
    expect(result.chapters[0]!.markdown).toBe(live.replace(old, word));
    expect(result.edits.some(e => e.status === 'applied')).toBe(true);
    expect(result.edits.some(e => e.reason === 'generated')).toBe(true);
    expect(applyDocxEdits(returned, { chapters: result.chapters }).chapters[0]!.markdown).toBe(live.replace(old, word));
  });

  it('keeps a generated dash off the identical list marker below it', () => {
    const open = ':::callout{type="card"}\n';
    const at = open.length;
    const doc = current(open + '- First\n:::');
    const plain = plainOf('Lemma 1 -');
    plain.map.fill(at);
    const { bytes } = buildFixture({
      variant: 'formatted', ...doc,
      frags: [{ block: 'b1', role: 'body', part: 0, target: { kind: 'markdown', chapter: 0 }, range: [at, at + 1], plain }],
    });
    const file = editDocx(bytes, xml => xml.replaceAll('Lemma 1 -', 'Lemma 1 +'));
    const result = applyDocxEdits(file, doc);
    expect(result.chapters[0]!.markdown).toBe(doc.chapters[0]!.markdown);
    expect(result.edits[0]?.reason).toBe('generated');
  });

  it.each(['a', '1', 'L', '.', 'b'])('keeps the single letter %s after a prefix that can contain it', ch => {
    const open = ':::callout{type="card"}\n';
    const at = open.length;
    const doc = current(open + ch + '\n:::');
    const before = 'Lemma\u00a01. ';
    const plain = plainOf(before + ch);
    plain.text = before + ch;
    plain.map.fill(at);
    const { bytes } = buildFixture({
      variant: 'formatted', ...doc,
      frags: [{ block: 'b1', role: 'body', part: 0, target: { kind: 'markdown', chapter: 0 }, range: [at, at + 1], plain }],
    });
    const file = editDocx(bytes, xml => xml.replaceAll(before + ch, before + 'X'));
    expect(applyDocxEdits(file, doc).chapters[0]!.markdown).toBe(open + 'X\n:::');
  });
});
