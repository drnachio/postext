// The text of a book opened from a shared-projects server by a
// proofreader (or a reader, or an earlier revision opened to look at) stays
// as the server has it: a suggestion's anchor is checked against the text
// of that revision, and only the editor in charge applies changes. The
// editor is read only then; this guard also turns away the text changes
// that come from elsewhere (the pages, the find bar, the chapter tools).

import type { Dispatch } from 'react';
import type { SandboxAction } from '../context/SandboxContext/state.js';

/** The actions that change a book's text or its chapters. */
const TEXT_ACTIONS: ReadonlySet<SandboxAction['type']> = new Set<SandboxAction['type']>([
  'SET_MARKDOWN',
  'EDIT_CHAPTER_MARKDOWN',
  'ADD_CHAPTER',
  'REMOVE_CHAPTER',
  'RENAME_CHAPTER',
  'MOVE_CHAPTER',
  'SET_COVER_MARKDOWN',
  'SPLIT_CHAPTER',
  'SPLIT_CHAPTER_AT_HEADINGS',
  'MERGE_CHAPTER_WITH_PREVIOUS',
]);

export const changesText = (action: SandboxAction): boolean => TEXT_ACTIONS.has(action.type);

/** `dispatch`, but a change of the text of a locked book (`locked` of the
 *  book on screen) goes nowhere. A book with no link is never locked. */
export function guardTextWrites(
  dispatch: Dispatch<SandboxAction>,
  activeProjectId: () => string | null,
  locked: (projectId: string) => boolean,
): Dispatch<SandboxAction> {
  return (action) => {
    if (changesText(action)) {
      const id = activeProjectId();
      if (id !== null && locked(id)) return;
    }
    dispatch(action);
  };
}
