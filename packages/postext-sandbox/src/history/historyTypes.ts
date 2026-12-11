// The history's public types: how a write enters it, the steps as they are
// described, and the options of a run (split out of sandboxHistory.ts to
// keep it under the size limit).

import type { EditorState } from '@codemirror/state';

/** How a configuration write enters the history: `false` not at all (a
 *  book being opened, a side effect of another change); `merge: false`
 *  as a step of its own, never joined with the writes around it. */
export type ConfigHistoryMeta = false | { merge?: boolean };

/** How a resource write enters the history: as a configuration write, and
 *  with `add` a resource the book does not have yet is a step too. */
export type ResourceHistoryMeta = false | { merge?: boolean; add?: boolean };

/** What made a group of steps, for the words that name it. */
export type HistoryGroupSource = 'word' | 'find' | 'gfm';

/** A group being gathered: see {@link SandboxHistory.group}. */
export interface HistoryGroup {
  /** Stop gathering: the steps gathered so far become the group. */
  close(): void;
}

/** A step as the toolbar, the announcements and the tools describe it. */
export type HistoryStepInfo =
  | { kind: 'text'; chapterId: string }
  | { kind: 'config'; paths: string[]; keys: string[] }
  | { kind: 'resource'; resourceId: string }
  /** The cover's Markdown (#1669). */
  | { kind: 'cover' }
  | { kind: 'group'; source: HistoryGroupSource; chapterIds: string[]; resourceIds: string[] };

/** The open editor of a chapter, as the history drives it. `run` undoes
 *  or redoes one step of its history, read only or not. */
export interface HistoryEditor {
  getState(): EditorState;
  run(dir: 'undo' | 'redo'): boolean;
}

export interface HistoryRunOptions {
  /** Show the chapter a text step belongs to (the keys and the toolbar
   *  do; the tools leave the chapter on screen alone). */
  follow?: boolean;
  /** Only a step of this kind: when the latest is of the other kind,
   *  nothing is run (and null is answered). */
  kind?: 'text' | 'config' | 'resource' | 'cover';
}
