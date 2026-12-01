// What a review does to the book: which chapter each suggestion is about
// and where its text is now, what accepting several of them changes in
// each chapter, and writing those changes as one step of the Sandbox's
// history (Undo takes them all back). Rejecting a suggestion changes no
// text. Pure but for the dispatch at the end.

import type { Dispatch } from 'react';
import { applyTextChanges, type TextChange } from '../book/textChanges.js';
import type { SandboxAction } from '../context/SandboxContext/state.js';
import { applyViewerEdit } from '../editor/viewerEdits.js';
import type { SandboxHistory } from '../history/sandboxHistory.js';
import type { Suggestion, SuggestionAnchor } from '../server/client.js';
import { chapterForSuggestion, type ChapterFiles } from '../server/chapterFiles.js';
import { applySuggestions, locateAnchor, reanchor, shiftRange } from './anchors.js';

/** The book as the review reads it (the Sandbox's state). */
export interface ReviewBook {
  chapters: readonly { id: string; title: string; markdown: string }[];
  activeChapterId: string;
  /** The chapter on screen as typed (mirrors its entry in `chapters`). */
  markdown: string;
}

export const chapterText = (book: ReviewBook, id: string): string | undefined =>
  id === book.activeChapterId ? book.markdown : book.chapters.find((c) => c.id === id)?.markdown;

/** Where a suggestion is in the book now: its chapter and range, or null
 *  for the chapter or the range when they are not found. */
export function placeOf(book: ReviewBook, files: ChapterFiles, s: Suggestion): { chapterId: string | null; range: { start: number; end: number } | null } {
  const chapterId = chapterForSuggestion(files, book.chapters, s);
  const text = chapterId ? chapterText(book, chapterId) : undefined;
  return { chapterId, range: text === undefined ? null : locateAnchor(text, s.ancla, s.anclaEnRevision, s.ajustada) };
}

/** The edits of one chapter that accepting suggestions makes. */
export interface ChapterReviewEdit {
  chapterId: string;
  changes: TextChange[];
  baseLength: number;
}

export interface AcceptancePlan {
  edits: ChapterReviewEdit[];
  /** Suggestions accepted with their change (or, comments, with none). */
  applied: string[];
  /** Ones that cannot be applied: their chapter or text was not found, or
   *  another one changes the same text. */
  skipped: { id: string; reason: 'chapter' | 'unanchored' | 'overlap' }[];
}

/** What accepting `list` does to `book`, chapter by chapter. */
export function planAcceptance(book: ReviewBook, files: ChapterFiles, list: readonly Suggestion[]): AcceptancePlan {
  const byChapter = new Map<string, Suggestion[]>();
  const skipped: AcceptancePlan['skipped'] = [];
  for (const s of list) {
    const id = chapterForSuggestion(files, book.chapters, s);
    if (!id) {
      // A comment changes nothing: it is accepted wherever it was.
      if (s.tipo !== 'comentario') skipped.push({ id: s.id, reason: 'chapter' });
      continue;
    }
    byChapter.set(id, [...(byChapter.get(id) ?? []), s]);
  }
  const edits: ChapterReviewEdit[] = [];
  const applied = new Set<string>(list.filter((s) => s.tipo === 'comentario').map((s) => s.id));
  for (const [chapterId, items] of byChapter) {
    const text = chapterText(book, chapterId) ?? '';
    const out = applySuggestions(text, items);
    for (const id of out.applied) applied.add(id);
    skipped.push(...out.skipped);
    if (out.changes.length > 0) edits.push({ chapterId, changes: out.changes, baseLength: text.length });
  }
  return { edits, applied: list.map((s) => s.id).filter((id) => applied.has(id)), skipped };
}

/** Write a plan's edits as one step of the history; the chapter on screen
 *  last, so its editor takes its changes as they are. */
export function writeReviewEdits(
  dispatch: Dispatch<SandboxAction>,
  history: Pick<SandboxHistory, 'group'> | null | undefined,
  edits: readonly ChapterReviewEdit[],
  activeChapterId: string,
): void {
  if (edits.length === 0) return;
  const ordered = [...edits].sort((a, b) => Number(a.chapterId === activeChapterId) - Number(b.chapterId === activeChapterId));
  history?.group('review', { chapters: ordered.map((e) => e.chapterId) });
  for (const e of ordered) {
    if (e.chapterId === activeChapterId) applyViewerEdit(dispatch, e.chapterId, e.changes, e.baseLength);
    else dispatch({ type: 'EDIT_CHAPTER_MARKDOWN', payload: { chapterId: e.chapterId, changes: e.changes, baseLength: e.baseLength } });
  }
}

/** The suggestions with the anchors carried past what was accepted here
 *  (`moved`, by id: see {@link movedAnchors}). */
export function withMoved(list: readonly Suggestion[], moved: Readonly<Record<string, SuggestionAnchor>> | undefined): Suggestion[] {
  return list.map((s) => (moved?.[s.id] ? { ...s, ajustada: moved[s.id] } : s));
}

/**
 * Where the open suggestions `others` are once a plan's edits are written
 * on `book` (as it is before them): each found where it is now, carried
 * past the edits of its chapter and anchored again with the context it
 * has then, so one right next to a suggestion accepted (its context
 * changed by it) is still found. One an edit touches is left out: its
 * text changed, and it stays unanchored. By suggestion id.
 */
export function movedAnchors(book: ReviewBook, files: ChapterFiles, edits: readonly ChapterReviewEdit[], others: readonly Suggestion[]): Record<string, SuggestionAnchor> {
  const out: Record<string, SuggestionAnchor> = {};
  for (const e of edits) {
    const before = chapterText(book, e.chapterId);
    if (before === undefined) continue;
    const after = applyTextChanges(before, e.changes);
    for (const s of others) {
      if (chapterForSuggestion(files, book.chapters, s) !== e.chapterId) continue;
      const at = locateAnchor(before, s.ancla, s.anclaEnRevision, s.ajustada);
      const moved = at && shiftRange(at, e.changes);
      const anchor = moved && reanchor(after, s.ancla, moved);
      if (anchor) out[s.id] = anchor;
    }
  }
  return out;
}
