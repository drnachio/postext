/**
 * The page editor's history (#1791): the states an undo goes back to,
 * with the edits a person makes in one go counted as one step. Pure, so
 * that the grouping is tested without a browser.
 */
import type { ViewerCaret } from '../types.js';

/** A state of the text: what an undo or a redo puts back. */
export interface HistoryState {
  markdown: string;
  selection: ViewerCaret | null;
}

interface Entry {
  before: HistoryState;
  after: HistoryState;
  /** What kind of edits it holds; null for one that takes no more. */
  group: string | null;
  time: number;
}

export interface History {
  /** Record a change. `inputType` decides what it joins: typing joins
   *  typing, a run of Backspaces is one step, a composition is one step
   *  from its first state to its end. */
  push(before: HistoryState, after: HistoryState, inputType: string, now: number): void;
  /** The state to go back to; null when there is none. */
  undo(): HistoryState | null;
  /** The state an undo left; null when nothing was undone. */
  redo(): HistoryState | null;
  readonly canUndo: boolean;
  readonly canRedo: boolean;
  /** The next edit starts a step of its own (the caret was moved, the
   *  text was set from outside). */
  seal(): void;
  clear(): void;
}

/** The kind of step an input joins; null for one that stands alone. */
export function groupOf(inputType: string): string | null {
  switch (inputType) {
    case 'insertText': return 'type';
    case 'insertCompositionText': return 'compose';
    case 'insertFromComposition': return 'compose';
    case 'deleteContentBackward': return 'back';
    case 'deleteContentForward': return 'forward';
    default: return null;
  }
}

const sameCaret = (a: ViewerCaret | null, b: ViewerCaret | null) => a === b || (!!a && !!b && a.anchor === b.anchor && a.focus === b.focus);

/**
 * `groupMs`: typing and deleting go on in the same step while no more
 * than this passes between two edits (default 1000). `limit`: the steps
 * kept (default 500).
 */
export function createHistory(options: { groupMs?: number; limit?: number } = {}): History {
  const groupMs = options.groupMs ?? 1000;
  const limit = Math.max(1, options.limit ?? 500);
  let entries: Entry[] = [];
  /** Entries `[0, at)` are done; those from `at` were undone. */
  let at = 0;

  return {
    push(before, after, inputType, now) {
      const group = groupOf(inputType);
      const last = at > 0 ? entries[at - 1] : undefined;
      // In the same go: the same kind of edit, from where the last one
      // left the text and the caret, soon after it. A composition is one
      // go however long it takes.
      const joins = !!last && group !== null && last.group === group && at === entries.length
        && last.after.markdown === before.markdown && sameCaret(last.after.selection, before.selection)
        && (group === 'compose' || now - last.time <= groupMs);
      if (joins) {
        last.after = after;
        last.time = now;
        if (inputType === 'insertFromComposition') last.group = null;
        // A go that ended on the text it started from (a composition
        // cancelled) is no step.
        if (last.after.markdown === last.before.markdown) {
          entries.pop();
          at = entries.length;
        }
        return;
      }
      entries = entries.slice(0, at);
      entries.push({ before, after, group: inputType === 'insertFromComposition' ? null : group, time: now });
      if (entries.length > limit) entries = entries.slice(entries.length - limit);
      at = entries.length;
    },
    undo() {
      if (at === 0) return null;
      at--;
      entries[at]!.group = null;
      return entries[at]!.before;
    },
    redo() {
      if (at >= entries.length) return null;
      at++;
      return entries[at - 1]!.after;
    },
    get canUndo() {
      return at > 0;
    },
    get canRedo() {
      return at < entries.length;
    },
    seal() {
      if (at > 0) entries[at - 1]!.group = null;
    },
    clear() {
      entries = [];
      at = 0;
    },
  };
}
