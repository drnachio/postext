'use client';

// The selection on the proofreader's screen, where no editor is mounted:
// a click, a drag or a double click on a page asks the editor to select
// text (`pendingEditorFocus`), and here that request is taken instead and
// turned into the book's selection, so the band above the page has the
// text selected and the page shows it, as it would with the editor open.

import { useEffect } from 'react';
import { useSandboxDispatch, useSandboxSelector } from '../context/SandboxContext.js';
import type { EditorSelection, PendingEditorFocus } from '../context/SandboxContext.js';

const WORD = /[\p{L}\p{M}\p{N}_'’]/u;

/** The word at `pos` in `text` (the one it ends, at its end), as a range;
 *  null between two non-word characters. */
export function wordAt(text: string, pos: number): { from: number; to: number } | null {
  const at = Math.max(0, Math.min(pos, text.length));
  const isWord = (i: number) => i >= 0 && i < text.length && WORD.test(text[i]!);
  let from = at;
  let to = at;
  if (!isWord(at) && !isWord(at - 1)) return null;
  while (isWord(from - 1)) from--;
  while (isWord(to)) to++;
  // Apostrophes belong inside a word, not at its edges.
  while (from < to && /['’]/.test(text[from]!)) from++;
  while (to > from && /['’]/.test(text[to - 1]!)) to--;
  return to > from ? { from, to } : null;
}

/** The selection a focus request makes in `markdown`, the chapter's
 *  text: kept inside it, a word when it asks for one. */
export function selectionOf(focus: PendingEditorFocus, markdown: string): EditorSelection {
  const clamp = (n: number) => Math.max(0, Math.min(n, markdown.length));
  let anchor = clamp(focus.anchor);
  let head = clamp(focus.head);
  if (focus.selectWord && anchor === head) {
    const word = wordAt(markdown, anchor);
    if (word) {
      anchor = word.from;
      head = word.to;
    }
  }
  return { from: Math.min(anchor, head), to: Math.max(anchor, head), head };
}

/** Takes the requests to select text while the editor is not there. The
 *  page draws the selection while the editor has the focus: on this
 *  screen the selection is always shown. */
export function usePageSelectionWithoutEditor(): void {
  const dispatch = useSandboxDispatch();
  const pending = useSandboxSelector((s) => s.pendingEditorFocus);
  const activeChapterId = useSandboxSelector((s) => s.activeChapterId);
  const markdown = useSandboxSelector((s) => s.markdown);
  useEffect(() => {
    dispatch({ type: 'SET_EDITOR_FOCUSED', payload: true });
    return () => dispatch({ type: 'SET_EDITOR_FOCUSED', payload: false });
  }, [dispatch]);
  useEffect(() => {
    if (pending === null) return;
    // The reducer switches to the chapter asked for in the same commit.
    if (pending.chapterId && pending.chapterId !== activeChapterId) return;
    // Set while the request stands, so the page knows it came from there.
    dispatch({ type: 'SET_SELECTION', payload: selectionOf(pending, markdown) });
    dispatch({ type: 'SET_PENDING_EDITOR_FOCUS', payload: null });
  }, [pending, activeChapterId, markdown, dispatch]);
}
