// The Glossary panel (#1990) drawn on the server: the list with each
// entry's kind, forms and uses, and an import's preview.

import { createElement as h } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { SandboxStoreContext } from '../../context/SandboxContext.js';
import { DEFAULT_LABELS } from '../../types/defaultLabels.js';
import { state, chapter } from '../../webmcp/tools/testHarness.js';
import { planImport } from '../../glossary/glossaryEdits.js';
import { GlossaryPanel } from './GlossaryPanel.js';
import { ImportPreview, ImportView } from './ImportView.js';

const chapters = [
  chapter('a', 'One', '# One\n\n:gls{pdfua} and :gls{pdfua} and :Gls{kerning}.\n'),
  chapter('b', 'Two', '# Two\n\n:::terms\npdfua:\n  short: PDF/UA\n  long: PDF for Universal Accessibility\nkerning:\n  term: kerning\n:::\n'),
];

function render(node: ReturnType<typeof h>, s = { ...state(), chapters, markdown: chapters[0]!.markdown }) {
  const store = { getSnapshot: () => s, subscribe: () => () => {}, dispatch: () => {} };
  return renderToString(h(SandboxStoreContext, { value: store as never }, node));
}

describe('the Glossary panel', () => {
  it('lists every entry with its kind, forms and uses', () => {
    const html = render(h(GlossaryPanel));
    expect(html).toContain('PDF/UA — PDF for Universal Accessibility');
    expect(html).toContain(DEFAULT_LABELS.glossaryPanelKindAcronym);
    expect(html).toContain(DEFAULT_LABELS.glossaryPanelUseCount.replace('__count__', '2'));
    expect(html).toContain(DEFAULT_LABELS.glossaryPanelUseOne);
    expect(html).toContain(`aria-label="${DEFAULT_LABELS.glossaryPanelInsertLabel.replace('__id__', 'pdfua')}"`);
  });

  it('says how to start when the book has no entry', () => {
    const empty = [chapter('a', 'One', '# One\n')];
    const html = render(h(GlossaryPanel), { ...state(), chapters: empty, markdown: empty[0]!.markdown });
    expect(html).toContain(DEFAULT_LABELS.glossaryPanelEmpty);
  });

  it('shows what an import does before it runs', () => {
    const plan = planImport(chapters, [{ id: 'html', short: 'HTML' }, { id: 'pdfua', short: 'X' }], 'b', 'skip');
    const html = render(h(ImportPreview, { labels: DEFAULT_LABELS, plan }));
    expect(html).toMatch(new RegExp(`${DEFAULT_LABELS.glossaryPanelStatusAdd}.*html.*${DEFAULT_LABELS.glossaryPanelStatusSkip}.*pdfua`, 's'));
    const view = render(h(ImportView, { labels: DEFAULT_LABELS, chapters, chapterOptions: [], defaultChapterId: 'b', onImport: () => {}, onCancel: () => {}, initialText: 'id,short\nhtml,HTML\n' }));
    expect(view).toContain(DEFAULT_LABELS.glossaryPanelImportSummary.replace('__add__', '1').replace('__replace__', '0').replace('__skip__', '0'));
  });
});

describe('plainForm', () => {
  it('drops Markdown emphasis and TeX delimiters from a symbol', async () => {
    const { plainForm } = await import('./EntryList.js');
    expect(plainForm('*λ*')).toBe('λ');
    expect(plainForm('$\\lambda$')).toBe('λ');
    expect(plainForm('**ε**')).toBe('ε');
    expect(plainForm('L/(mol cm)')).toBe('L/(mol cm)');
    expect(plainForm('snake_case_name')).toBe('snake_case_name');
  });
});
