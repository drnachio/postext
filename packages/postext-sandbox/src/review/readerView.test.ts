import { describe, expect, it } from 'vitest';
import type { ServerLink } from '../server/connection.js';
import { readerView, reviewModeOf, setReviewMode } from './reviewStore.js';
import { selectionOf, wordAt } from './readerSelection.js';

// Who sees the proofreader's screen (the page, the chapters and the
// suggestions, nothing else): a proofreader or a reader of a linked book.
// The editor in charge reviews in the Sandbox as it is; a designer, a
// book with no link or an earlier revision see the Sandbox as before.

const link = (role: ServerLink['role'], readOnly = false): ServerLink => ({
  url: 'http://localhost:8751', projectId: 'p1', projectName: 'Libro', revision: 3, role, locale: 'es', files: {}, ...(readOnly ? { readOnly } : {}),
});

describe('readerView', () => {
  it('is the proofreader’s and the reader’s screen', () => {
    for (const role of ['correccion', 'lectura'] as const) {
      expect(readerView(reviewModeOf('b1', link(role)), link(role))).toBe(true);
    }
  });

  it('leaves the editor in charge in the Sandbox, review mode on or off', () => {
    setReviewMode('b2', true);
    expect(reviewModeOf('b2', link('jefe'))).toBe(true);
    expect(readerView(true, link('jefe'))).toBe(false);
    setReviewMode('b2', false);
    expect(readerView(reviewModeOf('b2', link('jefe')), link('jefe'))).toBe(false);
  });

  it('changes nothing for a designer, a book with no link or an earlier revision', () => {
    expect(readerView(reviewModeOf('b1', link('diseno')), link('diseno'))).toBe(false);
    expect(readerView(reviewModeOf('b1', null), null)).toBe(false);
    expect(readerView(reviewModeOf('b1', link('correccion', true)), link('correccion', true))).toBe(false);
    expect(readerView(false, link('correccion'))).toBe(false);
  });
});

// A selection made on the page while no editor is mounted.

describe('selection without the editor', () => {
  const text = 'La hidrocefalia severa del lactante, d’Alembert.';

  it('finds the word a double click is on', () => {
    expect(wordAt(text, 5)).toEqual({ from: 3, to: 15 });
    // At its end, the word it ends.
    expect(text.slice(wordAt(text, 15)!.from, wordAt(text, 15)!.to)).toBe('hidrocefalia');
    expect(text.slice(wordAt(text, 40)!.from, wordAt(text, 40)!.to)).toBe('d’Alembert');
    expect(wordAt(text, 36)).toBeNull();
  });

  it('turns a request from the page into the selection', () => {
    expect(selectionOf({ anchor: 26, head: 3, selectWord: false }, text)).toEqual({ from: 3, to: 26, head: 3 });
    expect(selectionOf({ anchor: 5, head: 5, selectWord: true }, text)).toEqual({ from: 3, to: 15, head: 15 });
    // A caret stays a caret; offsets past the text are kept inside it.
    expect(selectionOf({ anchor: 9, head: 9, selectWord: false }, text)).toEqual({ from: 9, to: 9, head: 9 });
    expect(selectionOf({ anchor: 0, head: 999, selectWord: false }, text)).toEqual({ from: 0, to: text.length, head: text.length });
  });
});
