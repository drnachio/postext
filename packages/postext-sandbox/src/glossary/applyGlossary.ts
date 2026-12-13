// Glossary changes dispatched into the book (#1990): the panel and the
// tools both go through here, so an edit is one step of the Sandbox's one
// history (#899) whichever made it.

import type { Dispatch } from 'react';
import type { SandboxAction, SandboxState } from '../context/SandboxContext.js';
import { applyViewerEdits } from '../editor/viewerEdits.js';
import type { GlossaryChapter } from './bookGlossary.js';
import type { ChapterEdit } from './glossaryEdits.js';
import { glossaryUseMarkup, type UseVariant } from './useMarkup.js';

/** The chapters with the text each holds now (the one in the editor from
 *  the editor's text). */
export function glossaryChapters(s: Pick<SandboxState, 'chapters' | 'activeChapterId' | 'markdown'>): GlossaryChapter[] {
  return s.chapters.map((c) => ({ id: c.id, title: c.title, markdown: c.id === s.activeChapterId ? s.markdown : c.markdown }));
}

/** Dispatch a plan's edits, every chapter of it as one step. */
export function applyGlossaryEdits(dispatch: Dispatch<SandboxAction>, edits: readonly ChapterEdit[], activeChapterId: string): void {
  applyViewerEdits(dispatch, edits, activeChapterId);
}

/** Insert a use of `id` at the caret of the chapter on screen (over the
 *  selection, whose words become the use's own words), and leave the caret
 *  after it for the next one and for the editor when it opens. The markup
 *  inserted, or null when there is no chapter text. */
export function insertGlossaryUse(dispatch: Dispatch<SandboxAction>, s: Pick<SandboxState, 'markdown' | 'activeChapterId' | 'selection'>, id: string, variant: UseVariant): { markup: string; at: number } | null {
  const text = s.markdown;
  const from = Math.max(0, Math.min(s.selection.from, s.selection.to, text.length));
  const to = Math.min(text.length, Math.max(s.selection.from, s.selection.to));
  const words = text.slice(from, to);
  const markup = glossaryUseMarkup(id, variant, words);
  // Words that cannot stand in brackets are kept, and the use goes after them.
  const replaces = markup.includes(`[${words}]`) && words !== '';
  const at = replaces ? from : to;
  applyViewerEdits(dispatch, [{ chapterId: s.activeChapterId, changes: [{ from: at, to: replaces ? to : at, insert: markup, expect: replaces ? words : '' }], baseLength: text.length }], s.activeChapterId);
  const caret = at + markup.length;
  dispatch({ type: 'SET_SELECTION', payload: { from: caret, to: caret, head: caret } });
  dispatch({ type: 'SET_PENDING_EDITOR_FOCUS', payload: { chapterId: s.activeChapterId, anchor: caret, head: caret, selectWord: false, keepFocus: true } });
  return { markup, at };
}

/** Open the text at a use (or an entry): the Text panel with it selected. */
export function goToGlossaryText(dispatch: Dispatch<SandboxAction>, chapterId: string, from: number, to: number): void {
  dispatch({ type: 'SET_PANEL', payload: 'markdown' });
  dispatch({ type: 'SET_PENDING_EDITOR_FOCUS', payload: { chapterId, anchor: from, head: to, selectWord: false } });
}
