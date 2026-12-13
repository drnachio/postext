// The Formula reading section (#1978): the formula round the caret, the
// empty state, and the book's formulas with `math` warnings.
import { createElement as h } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import type { PostextConfig } from 'postext';
import { SandboxStoreContext } from '../../../../context/SandboxContext.js';
import { DEFAULT_LABELS } from '../../../../types/defaultLabels.js';
import type { Warning } from '../../../../warnings/types.js';
import { MathReadingSection } from './MathReadingSection.js';

function render(markdown: string, head: number, warnings: Warning[] = [], config: PostextConfig = {}): string {
  const state = { config, resources: [], labels: DEFAULT_LABELS, locale: 'en', markdown, selection: { from: head, to: head, head }, chapters: [{ id: 'c1' }] };
  const store = { getSnapshot: () => state, subscribe: () => () => {}, dispatch: () => {}, warningsRef: { current: warnings } };
  return renderToString(h(SandboxStoreContext, { value: store as never }, h(MathReadingSection)));
}

describe('Formula reading section', () => {
  it('reads the formula round the caret', () => {
    const html = render('Let $x^2$ be.', 6);
    expect(html).toContain(DEFAULT_LABELS.mathReadingInline);
    expect(html).toContain('x^2');
    expect(html).toContain(DEFAULT_LABELS.mathReadingLoading);
    expect(html).not.toContain(DEFAULT_LABELS.mathReadingEmpty);
  });

  it('says how to pick one when the caret is outside every formula', () => {
    const html = render('Let $x^2$ be.', 1);
    expect(html).toContain(DEFAULT_LABELS.mathReadingEmpty.split('.')[0]);
    expect(html).toContain(DEFAULT_LABELS.mathReadingNoWarnings);
  });

  it('lists the formulas with math warnings, each with a way to the text', () => {
    const warnings: Warning[] = [
      { id: 'w1', payload: { kind: 'math', problem: 'macroUnknown', name: '\\foo', text: '\\foo + 1' }, sourceStart: 0, sourceEnd: 9, line: 3 },
      { id: 'w2', payload: { kind: 'math', problem: 'speechUnavailable', name: 'ja' } },
      { id: 'w3', payload: { kind: 'invalidMath', tex: 'x', message: 'no' } },
    ];
    const html = render('Text', 0, warnings);
    expect(html).toContain('\\foo + 1');
    expect(html).toContain(DEFAULT_LABELS.mathReadingWarningsCount.replace('__count__', '1'));
    expect(html).toContain(DEFAULT_LABELS.mathReadingShowInText);
    expect(html).toContain(`${DEFAULT_LABELS.warningsLineLabel} 3`);
    // The book-wide warning is a note above the list.
    expect(html).toContain('ja');
  });
});
