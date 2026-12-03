// Planning lives in postext/review (#1757); writing a plan into the book
// goes through the Sandbox's editor and history.

import type { Dispatch } from 'react';
import type { ExerciseStyleRenamePlan } from 'postext/review';
import type { SandboxAction } from '../context/SandboxContext.js';
import { applyViewerEdit } from '../editor/viewerEdits.js';

export { reboxExercises, planExerciseStyleRename, type ExerciseStyleRenamePlan } from 'postext/review';

/** Write `plan`: the fences of each chapter (the one in the editor through
 *  the editor), then the styles as one design step. The steps it added. */
export function applyExerciseStyleRename(dispatch: Dispatch<SandboxAction>, plan: ExerciseStyleRenamePlan, activeChapterId?: string): number {
  for (const c of plan.chapters) {
    if (c.chapterId === activeChapterId) applyViewerEdit(dispatch, c.chapterId, c.changes, c.baseLength);
    else dispatch({ type: 'EDIT_CHAPTER_MARKDOWN', payload: { chapterId: c.chapterId, changes: c.changes, baseLength: c.baseLength } });
  }
  dispatch({ type: 'UPDATE_CONFIG', payload: { exerciseStyles: plan.exerciseStyles.length > 0 ? plan.exerciseStyles : undefined }, history: { merge: false } });
  return plan.chapters.length + 1;
}
