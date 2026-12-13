// Words of an entry written out where a use was meant (#1991): the
// `glossaryUnmarkedUse` warning and what it leaves out.
import { describe, expect, it } from 'vitest';
import { unmarkedUses } from '../../glossary/unmarked.js';
import { glossaryWarnings, glossaryWarningText } from '../../glossary/warnings.js';
import { entriesOfMarkdown } from '../../glossary/entries.js';
import { resolveGlossaryConfig, stripGlossaryDefaults } from '../../defaults/structure/glossary.js';
import { collectContentWarnings } from '../../pipeline/contentWarnings/sourceWarnings.js';
import type { GlossaryEntry } from '../../types/structure/glossary.js';

const ENTRIES: GlossaryEntry[] = [
  { id: 'pdfua', short: 'PDF/UA', long: 'PDF for Universal Accessibility' },
  { id: 'pdf', short: 'PDF', long: 'Portable Document Format' },
  { id: 'kerning', term: 'kerning' },
  { id: 'point', term: 'point size' },
  { id: 'lambda', symbol: '$\\lambda$' },
  { id: 'kumi', term: '組版' },
];

const found = (md: string, entries = ENTRIES) => unmarkedUses(md, entries).map((u) => [u.id, u.text]);

describe('unmarked uses', () => {
  it('finds short forms as written and terms with any first letter', () => {
    expect(found('Save as PDF/UA, a PDF; then Kerning and kernings. Each Point Size.')).toEqual([
      ['pdfua', 'PDF/UA'], ['pdf', 'PDF'], ['kerning', 'Kerning'], ['kerning', 'kernings'], ['point', 'Point Size'],
    ]);
  });
  it('keeps abbreviations case-sensitive and matches whole words', () => {
    expect(found('pdf files, PDFs, a PDF’s pages, PDFX and kerningly')).toEqual([['pdf', 'PDFs'], ['pdf', 'PDF']]);
  });
  it('gives the offsets of the words', () => {
    const md = 'One\n\nThe PDF.';
    const [u] = unmarkedUses(md, ENTRIES);
    expect(md.slice(u!.sourceStart, u!.sourceEnd)).toBe('PDF');
  });
  it('matches Chinese and Japanese terms without spaces around them', () => {
    expect(found('日本語の組版の規則')).toEqual([['kumi', '組版']]);
    expect(found('使用PDF格式')).toEqual([['pdf', 'PDF']]);
  });
  it('leaves out code, maths, headings, links, uses, attributes and notes', () => {
    const md = [
      '# PDF in a heading',
      'Setext PDF',
      '======',
      '```',
      'PDF in a fence',
      '```',
      'Code `PDF` and :gls{pdf} and :gls[the PDF]{pdf} and [a PDF](https://x.org/PDF).',
      'Maths $PDF$ and \\(PDF\\), <https://pdf.org/PDF> and https://x.org/PDF ok.',
      '$$',
      'PDF',
      '$$',
      ':::callout{title="PDF"}',
      'Body PDF.',
      ':::',
      'A note[^PDF] and {PDF} and <span title="PDF">x</span>.',
      '[PDF]: https://x.org',
      '<!-- PDF',
      'PDF -->',
      '[^PDF]: The PDF note.',
    ].join('\n');
    expect(found(md)).toEqual([['pdf', 'PDF'], ['pdf', 'PDF']]);
    const lines = unmarkedUses(md, ENTRIES).map((u) => md.slice(0, u.sourceStart).split('\n').length);
    expect(lines).toEqual([13, 19]);
  });
  it('leaves out the :::terms blocks and the list', () => {
    const md = ':::terms\npdf:\n  short: PDF\n  description: A PDF file.\n:::\n\n:::glossary{list=abbreviations}\n\nA PDF.';
    expect(found(md, entriesOfMarkdown(md))).toEqual([['pdf', 'PDF']]);
  });
  it('skips symbols and entries with check: false', () => {
    const md = ':::terms\npdf:\n  short: PDF\n  check: false\nkerning:\n  term: kerning\n:::\n\nA PDF with kerning and $\\lambda$.';
    const entries = entriesOfMarkdown(md);
    expect(entries[0]!.check).toBe(false);
    expect(found(md, [...entries, { id: 'lambda', symbol: '$\\lambda$' }])).toEqual([['kerning', 'kerning']]);
  });
});

describe('the glossaryUnmarkedUse warning', () => {
  const md = ':::terms\npdf:\n  short: PDF\n:::\n\nA PDF and :gls{pdf}.';
  it('is off by default', () => {
    expect(glossaryWarnings(md, undefined, resolveGlossaryConfig({}), undefined)).toEqual([]);
    expect(glossaryWarnings(md, undefined, undefined, undefined)).toEqual([]);
    expect(collectContentWarnings(md, {}).filter((w) => w.kind === 'glossaryUnmarkedUse')).toEqual([]);
  });
  it('reports each occurrence when glossary.checks.unmarkedUse is on', () => {
    const glossary = resolveGlossaryConfig({ checks: { unmarkedUse: true } });
    expect(glossaryWarnings(md, undefined, glossary, undefined, 4)).toEqual([
      { kind: 'glossaryUnmarkedUse', id: 'pdf', text: 'PDF', sourceStart: md.indexOf('A PDF') + 6, sourceEnd: md.indexOf('A PDF') + 9 },
    ]);
    const all = collectContentWarnings(`---\ntitle: x\n---\n${md}`, { glossary: { checks: { unmarkedUse: true } } });
    const w = all.find((x) => x.kind === 'glossaryUnmarkedUse');
    expect(w).toMatchObject({ kind: 'glossaryUnmarkedUse', id: 'pdf', text: 'PDF' });
    expect(`---\ntitle: x\n---\n${md}`.slice(w!.sourceStart, w!.sourceEnd)).toBe('PDF');
  });
  it('knows the entries other chapters define', () => {
    const glossary = resolveGlossaryConfig({ checks: { unmarkedUse: true } });
    const warnings = glossaryWarnings('Kerning matters.', undefined, glossary, { entries: [{ id: 'kerning', term: 'kerning' }] });
    expect(warnings).toMatchObject([{ kind: 'glossaryUnmarkedUse', id: 'kerning', text: 'Kerning' }]);
  });
  it('reads the text this version prints', () => {
    const glossary = resolveGlossaryConfig({ checks: { unmarkedUse: true } });
    const conditions = { axes: { audience: { values: ['a', 'b'] } }, values: { output: 'pdf', audience: 'a' }, variables: {} };
    const text = ':::terms\npdf:\n  short: PDF\n:::\n\n:::when{audience=b}\nA PDF.\n:::\n\nThe PDF.';
    const warnings = glossaryWarnings(text, conditions as never, glossary, undefined);
    expect(warnings).toHaveLength(1);
    expect(text.slice(warnings[0]!.sourceStart!, warnings[0]!.sourceEnd!)).toBe('PDF');
    expect(warnings[0]!.sourceStart).toBe(text.lastIndexOf('PDF'));
  });
  it('round-trips the setting and words its text', () => {
    expect(stripGlossaryDefaults({ checks: { unmarkedUse: false } })).toBeUndefined();
    expect(stripGlossaryDefaults({ checks: { unmarkedUse: true } })).toEqual({ checks: { unmarkedUse: true } });
    expect(glossaryWarningText({ kind: 'glossaryUnmarkedUse', id: 'pdf', text: 'PDF' })).toContain(':gls{pdf}');
  });
});
