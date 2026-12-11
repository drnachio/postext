// "Normalise to Postext" (#1950): a chapter written in GitHub-flavoured
// Markdown rewritten once in Postext's own syntax, from the chapter's
// menu. The engine does the rewriting (`normalizeGfm`): each pipe table and
// each image alone on its line becomes a `::resource{id="…"}` line and a
// resource of the book, reference links and autolinks become inline links.
// Here the result reaches the book as one step of the history: the text
// edit and the resources it adds, taken back and put back together.

import { normalizeGfm, type NormalizedGfm, type PostextConfig, type Resource } from 'postext';
import type { SandboxAction } from '../context/SandboxContext.js';
import { applyViewerEdit } from '../editor/viewerEdits.js';
import type { SandboxHistory } from '../history/sandboxHistory.js';
import { minimalChange } from './textChanges.js';

/** What normalising a chapter would do: the engine's answer and the
 *  resources it adds to the book. */
export interface ChapterGfmNormalization extends NormalizedGfm {
  added: Resource[];
}

/** The chapter's text normalised against the book's resources, or null when
 *  the engine cannot read it. */
export function chapterGfmNormalization(markdown: string, resources: readonly Resource[], config?: PostextConfig): ChapterGfmNormalization | null {
  let result: NormalizedGfm;
  try {
    result = normalizeGfm(markdown, resources, config);
  } catch {
    return null;
  }
  const had = new Set(resources.map((r) => r.id));
  return { ...result, added: result.resources.filter((r) => !had.has(r.id)) };
}

/** Whether normalising changes anything: a table, an image or a link to
 *  rewrite. */
export function hasGfmToNormalize(n: ChapterGfmNormalization | null): n is ChapterGfmNormalization {
  return n !== null && n.tables + n.images + n.links > 0;
}

/**
 * Write a normalisation into the book: the resources it adds, then the
 * chapter's text (through its editor when it is the chapter on screen),
 * gathered into one step of the history. `from` is the chapter's text the
 * normalisation was made from; false when the text has changed since (the
 * caller normalises again).
 */
export function writeGfmNormalization(
  dispatch: (action: SandboxAction) => void,
  history: Pick<SandboxHistory, 'group'> | null | undefined,
  target: { chapterId: string; activeChapterId: string | null; from: string; current: string },
  n: ChapterGfmNormalization,
  now = Date.now(),
): boolean {
  if (target.current !== target.from) return false;
  const change = minimalChange(target.from, n.markdown);
  if (!change && n.added.length === 0) return true;
  // The open editor reports its edit a render later: the group waits for
  // it, and closes once every step it expects has come.
  history?.group('gfm', { chapters: change ? [target.chapterId] : [], resources: n.added.map((r) => r.id) });
  for (const r of n.added) {
    dispatch({ type: 'UPSERT_RESOURCE', payload: { ...r, createdAt: now, updatedAt: now }, history: { merge: false, add: true } });
  }
  if (change) {
    if (target.chapterId === target.activeChapterId) applyViewerEdit(dispatch, target.chapterId, [change], target.from.length);
    else dispatch({ type: 'EDIT_CHAPTER_MARKDOWN', payload: { chapterId: target.chapterId, changes: [change], baseLength: target.from.length } });
  }
  return true;
}
