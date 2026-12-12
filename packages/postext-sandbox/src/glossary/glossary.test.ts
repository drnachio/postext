import { describe, expect, it } from 'vitest';
import { entriesOfMarkdown, type GlossaryEntry } from 'postext';
import { applyTextChanges } from '../book/textChanges.js';
import { bookGlossary, glossaryUsesOf, type GlossaryChapter } from './bookGlossary.js';
import { planDeleteEntry, planImport, planSaveEntry, addEntriesChange, type ChapterEdit } from './glossaryEdits.js';
import { termsSourcesOf } from './termsSource.js';
import { serializeEntry, serializeTermsBlock, yamlScalar } from './termsYaml.js';
import { glossaryUseMarkup } from './useMarkup.js';

// The Glossary panel's text side (#1990): entries written in postext's
// `:::terms` YAML, and edits that leave every other entry as written.

const read = (md: string) => entriesOfMarkdown(md);
const roundTrip = (entry: GlossaryEntry) => read(serializeTermsBlock([entry]))[0];

const apply = (chapters: GlossaryChapter[], edits: ChapterEdit[]): GlossaryChapter[] =>
  chapters.map((c) => {
    const e = edits.find((x) => x.chapterId === c.id);
    return e ? { ...c, markdown: applyTextChanges(c.markdown, e.changes) } : c;
  });

const ch = (id: string, markdown: string): GlossaryChapter => ({ id, title: id, markdown });

describe('an entry written as YAML', () => {
  it('reads back as the same entry, whatever its text holds', () => {
    const entries: GlossaryEntry[] = [
      { id: 'pdfua', short: 'PDF/UA', long: 'PDF for Universal Accessibility', description: 'The ISO standard: accessible PDF files.' },
      { id: 'kerning', term: 'kerning', plural: 'kernings', description: 'Space # between letters', seeAlso: ['tracking', 'letter-spacing'] },
      { id: 'lambda', symbol: '$\\lambda$', unit: 'nm', description: '"Wavelength", in nanometres', sort: 'lambda' },
      { id: 'yes', term: 'yes', description: '- a dash first', see: ['no'] },
      { id: '2024', term: '1.5', description: 'Numbers stay strings', list: 'numbers' },
      { id: 'tab', term: 'a\ttab', description: 'ends with a colon:' },
      { id: 'flow', term: 'x', seeAlso: ['a,b', 'c'] },
      { id: 'quiet', term: 'quiet', check: false },
    ];
    for (const e of entries) expect(roundTrip(e)).toEqual(e);
  });

  it('writes kind only when the fields would read as another kind', () => {
    expect(serializeEntry({ id: 'pdf', kind: 'acronym', short: 'PDF' })).toBe('pdf:\n  short: PDF');
    expect(serializeEntry({ id: 'x', kind: 'symbol', term: 'x' })).toBe('x:\n  kind: symbol\n  term: x');
    expect(roundTrip({ id: 'x', kind: 'symbol', term: 'x' })).toEqual({ id: 'x', kind: 'symbol', term: 'x' });
    expect(serializeEntry({ id: 'empty' })).toBe('empty: {}');
  });

  it('follows the list form and the indents of a block', () => {
    const style = { form: 'list' as const, entryIndent: '', fieldIndent: '    ', blankBetween: false };
    expect(serializeEntry({ id: 'pdf', short: 'PDF', long: 'Portable Document Format' }, style)).toBe('- id: pdf\n    short: PDF\n    long: Portable Document Format');
    expect(yamlScalar('true')).toBe('"true"');
    expect(yamlScalar('plain words')).toBe('plain words');
  });
});

const BOOK = [
  ch('one', [
    '# One',
    '',
    'A file that meets :gls{pdfua} is tagged. `:gls{pdfua}` in code is not a use.',
    '',
    ':::terms',
    '# comment kept',
    'pdfua:',
    '  short: PDF/UA',
    "  long: 'PDF for Universal Accessibility'   # quoted on purpose",
    '',
    'kerning:',
    '    term: kerning',
    '    description: >-',
    '      The space between',
    '      two letters.',
    ':::',
    '',
  ].join('\n')),
  ch('two', '# Two\n\n:Gls{kerning} and :glspl{kerning}, :gls[the standard]{pdfua}, :gls{nope}.\n\n```\n:gls{pdfua}\n```\n'),
];

describe('the book glossary', () => {
  it('lists every entry with where it is used, code left out', () => {
    const g = bookGlossary(BOOK);
    expect(g.entries.map((e) => [e.entry.id, e.kind, e.headword, e.useCount])).toEqual([['pdfua', 'acronym', 'PDF/UA', 2], ['kerning', 'term', 'kerning', 2]]);
    expect(g.entries[0]!.uses.map((u) => [u.chapterIndex, u.count])).toEqual([[0, 1], [1, 1]]);
    expect(g.undefinedIds).toEqual(['nope']);
    const first = g.entries[1]!.uses[0]!.first;
    expect(BOOK[1]!.markdown.slice(first.from, first.to)).toBe(':Gls{kerning}');
    expect(glossaryUsesOf(':gls{#pdfua short}')).toEqual([{ id: 'pdfua', from: 0, to: 18 }]);
  });

  it('finds each entry in its block', () => {
    const [block] = termsSourcesOf(BOOK[0]!.markdown);
    expect(block!.entries.map((e) => e.id)).toEqual(['pdfua', 'kerning']);
    expect(block!.style).toMatchObject({ form: 'map', blankBetween: true });
  });
});

describe('writing entries back', () => {
  it('changes one entry and keeps the others byte for byte', () => {
    const plan = planSaveEntry(BOOK, { id: 'kerning', term: 'kerning', description: 'Space between a pair of letters.' }, { originalId: 'kerning' });
    expect(plan.ok).toBe(true);
    if (!plan.ok) return;
    const after = apply(BOOK, plan.edits)[0]!.markdown;
    const before = BOOK[0]!.markdown;
    // Everything up to the changed entry is the same text.
    const cut = before.indexOf('kerning:');
    expect(after.slice(0, cut)).toBe(before.slice(0, cut));
    expect(after.slice(cut)).toBe('kerning:\n    term: kerning\n    description: Space between a pair of letters.\n:::\n');
    expect(read(after).find((e) => e.id === 'pdfua')).toEqual({ id: 'pdfua', short: 'PDF/UA', long: 'PDF for Universal Accessibility' });
  });

  it('renames the uses with the id', () => {
    const plan = planSaveEntry(BOOK, { id: 'pdf-ua', short: 'PDF/UA' }, { originalId: 'pdfua' });
    if (!plan.ok) throw new Error(plan.reason);
    expect(plan.renamedUses).toBe(2);
    const next = apply(BOOK, plan.edits);
    expect(next[1]!.markdown).toContain(':gls[the standard]{pdf-ua}');
    // Code is left as written.
    expect(next[1]!.markdown).toContain('```\n:gls{pdfua}\n```');
    expect(next[0]!.markdown).toContain('`:gls{pdfua}` in code');
  });

  it('adds to the last block in its style, or a new block at the end', () => {
    const plan = planSaveEntry(BOOK, { id: 'tracking', term: 'tracking' }, { chapterId: 'one' });
    if (!plan.ok) throw new Error(plan.reason);
    const after = apply(BOOK, plan.edits)[0]!.markdown;
    expect(after.startsWith(BOOK[0]!.markdown.slice(0, BOOK[0]!.markdown.lastIndexOf(':::')))).toBe(true);
    expect(after).toContain('two letters.\n\ntracking:\n    term: tracking\n:::\n');
    const fresh = planSaveEntry(BOOK, { id: 'tracking', term: 'tracking' }, { chapterId: 'two' });
    if (!fresh.ok) throw new Error(fresh.reason);
    expect(apply(BOOK, fresh.edits)[1]!.markdown.endsWith('```\n\n:::terms\ntracking:\n  term: tracking\n:::\n')).toBe(true);
    expect(addEntriesChange('Text', [{ id: 'a', term: 'a' }])!.insert).toBe('\n\n:::terms\na:\n  term: a\n:::\n');
  });

  it('refuses an id taken or not one word', () => {
    expect(planSaveEntry(BOOK, { id: 'pdfua', term: 'x' }, { chapterId: 'two' })).toEqual({ ok: false, reason: 'takenId' });
    expect(planSaveEntry(BOOK, { id: 'two words', term: 'x' }, { chapterId: 'two' })).toEqual({ ok: false, reason: 'invalidId' });
    expect(planSaveEntry(BOOK, { id: 'pdfua', term: 'x' }, { originalId: 'kerning' })).toEqual({ ok: false, reason: 'takenId' });
  });

  it('deletes an entry with its blank line', () => {
    const plan = planDeleteEntry(BOOK, 'kerning');
    if (!plan.ok) throw new Error(plan.reason);
    const after = apply(BOOK, plan.edits)[0]!.markdown;
    expect(after).toContain("  long: 'PDF for Universal Accessibility'   # quoted on purpose\n:::\n");
    expect(read(after).map((e) => e.id)).toEqual(['pdfua']);
    const first = planDeleteEntry(BOOK, 'pdfua');
    if (!first.ok) throw new Error(first.reason);
    expect(apply(BOOK, first.edits)[0]!.markdown).toContain(':::terms\n# comment kept\nkerning:\n');
  });

  it('works on a block written as a list', () => {
    const list = [ch('l', ':::terms\n- id: a\n  term: alpha\n- id: b\n  term: beta\n:::\n')];
    const plan = planSaveEntry(list, { id: 'a', term: 'Alpha' }, { originalId: 'a' });
    if (!plan.ok) throw new Error(plan.reason);
    expect(apply(list, plan.edits)[0]!.markdown).toBe(':::terms\n- id: a\n  term: Alpha\n- id: b\n  term: beta\n:::\n');
  });
});

describe('an import', () => {
  it('adds new ids, skips or replaces the ones the book has', () => {
    const incoming: GlossaryEntry[] = [
      { id: 'tracking', term: 'tracking' },
      { id: 'pdfua', short: 'PDF/UA', long: 'Universal Accessibility' },
      { id: 'tracking', term: 'again' },
      { id: 'bad id', term: 'x' },
    ];
    const skip = planImport(BOOK, incoming, 'two', 'skip');
    expect(skip.items.map((i) => i.status)).toEqual(['add', 'skip', 'repeat', 'invalid']);
    expect(skip.items[1]!.existingChapter).toBe(0);
    expect(skip.edits.map((e) => e.chapterId)).toEqual(['two']);
    const replace = planImport(BOOK, incoming, 'two', 'replace');
    expect(replace).toMatchObject({ added: 1, replaced: 1, skipped: 2 });
    const next = apply(BOOK, replace.edits);
    const all = bookGlossary(next).entries.map((e) => e.entry);
    expect(all).toContainEqual({ id: 'pdfua', short: 'PDF/UA', long: 'Universal Accessibility' });
    expect(all).toContainEqual({ id: 'tracking', term: 'tracking' });
    expect(next[0]!.markdown).toContain('kerning:\n    term: kerning\n    description: >-\n');
  });
});

describe('a use', () => {
  it('is written in each variant', () => {
    expect(glossaryUseMarkup('pdfua')).toBe(':gls{pdfua}');
    expect(glossaryUseMarkup('pdfua', 'Glspl')).toBe(':Glspl{pdfua}');
    expect(glossaryUseMarkup('pdfua', 'short')).toBe(':gls{pdfua short}');
    expect(glossaryUseMarkup('pdfua', 'gls', 'the standard')).toBe(':gls[the standard]{pdfua}');
  });
});
