import { describe, expect, it } from 'vitest';
import { chapter, harness } from '../testHarness.js';

// The glossary tools (#1990): the Glossary panel's list, edits and import.

const book = () => {
  const chapters = [
    chapter('a', 'One', '# One\n\nA file that meets :gls{pdfua} is tagged.\n'),
    chapter('b', 'Two', '# Two\n\n:::terms\npdfua:\n  short: PDF/UA\n  long: PDF for Universal Accessibility\n:::\n'),
  ];
  return { chapters, markdown: chapters[0]!.markdown };
};

describe('the glossary tools', () => {
  it('list the entries with their uses', async () => {
    const read = await harness(book()).call('sandbox_list_assets', { kind: 'glossary' });
    expect(read.entries).toEqual([expect.objectContaining({ entry: { id: 'pdfua', short: 'PDF/UA', long: 'PDF for Universal Accessibility' }, kind: 'acronym', chapter: 2, uses: 1, byChapter: [{ chapter: 1, uses: 1, first: { from: 25, to: 36 } }] })]);
  });

  it('add, change and delete an entry, each a step sandbox_undo takes back', async () => {
    const { call, get } = harness(book());
    expect(await call('sandbox_edit_glossary', { action: 'save', entry: { id: 'kerning', term: 'kerning', description: 'Space between letters.' }, wait: false })).toMatchObject({ saved: 'kerning', chapter: 2 });
    expect(get().chapters[1]!.markdown).toContain('  long: PDF for Universal Accessibility\nkerning:\n  term: kerning\n  description: Space between letters.\n:::\n');
    const changed = await call('sandbox_edit_glossary', { action: 'save', originalId: 'pdfua', entry: { id: 'pdf-ua', description: 'Accessible PDF.' }, wait: false });
    expect(changed).toMatchObject({ saved: 'pdf-ua', renamedUses: 1 });
    expect(get().chapters[0]!.markdown).toContain(':gls{pdf-ua}');
    expect(get().chapters[1]!.markdown).toContain('pdf-ua:\n  short: PDF/UA\n  long: PDF for Universal Accessibility\n  description: Accessible PDF.\n');
    expect((await call('sandbox_edit_glossary', { action: 'delete', id: 'kerning', wait: false })).deleted).toBe('kerning');
    expect(get().chapters[1]!.markdown).not.toContain('kerning');
    expect((await call('sandbox_undo', {})).ok).toBe(true);
    expect(get().chapters[1]!.markdown).toContain('kerning:');
    expect((await call('sandbox_edit_glossary', { action: 'save', entry: { id: 'pdf-ua', term: 'x' } })).error).toMatch(/already has this id/);
  });

  it('import a CSV, with a dry run first', async () => {
    const { call, get } = harness(book());
    const csv = 'id,short,long,definition\npdfua,PDF/UA,Other,Changed\nhtml,HTML,HyperText Markup Language,The language of the web\n';
    const dry = await call('sandbox_edit_glossary', { action: 'import', text: csv, dryRun: true });
    expect(dry).toMatchObject({ format: 'csv', added: 1, replaced: 0, leftOut: 1, changed: false });
    expect(get().chapters[1]!.markdown).not.toContain('html');
    const run = await call('sandbox_edit_glossary', { action: 'import', text: csv, conflicts: 'replace', chapter: 1, wait: false });
    expect(run).toMatchObject({ added: 1, replaced: 1, chapter: 1, changed: true });
    expect(get().chapters[0]!.markdown).toContain(':::terms\nhtml:\n  short: HTML\n');
    expect(get().chapters[1]!.markdown).toContain('  long: Other\n  description: Changed\n');
  });

  it('insert a use at the caret', async () => {
    const { call, get } = harness({ ...book(), selection: { from: 7, to: 7, head: 7 } });
    expect(await call('sandbox_edit_glossary', { action: 'insert', id: 'pdfua', variant: 'short', wait: false })).toMatchObject({ inserted: ':gls{pdfua short}', chapter: 1, at: 7 });
    expect(get().chapters[0]!.markdown.startsWith('# One\n\n:gls{pdfua short}A file')).toBe(true);
    expect(get().selection.from).toBe(7 + ':gls{pdfua short}'.length);
  });
});
