/**
 * Writing on the page (#1791): what a host asks of the viewer and what it
 * is told. The viewer takes the keys, the IME and the clipboard and says
 * what the person did; it changes nothing of the text itself.
 */
import type { TextRange } from 'postext';
import type { CaretInput, ViewerCancelable, ViewerCaret } from '../types.js';

export interface ViewerEditOptions {
  /**
   * The pages take text: the viewer draws the caret (as `caret: true`
   * does), holds the keyboard's focus in an input surface placed at the
   * caret, and tells what the person does as `edit` events. Nothing of
   * the text changes until the host gives the next document
   * (`setDocument` with the Markdown and the caret). Changes on a live
   * viewer (`setOptions`).
   */
  editable?: boolean;
  /**
   * What the host hears of a composition (an IME, a dead key, the accent
   * menu). `'steps'` (the default): each state of the composed text is an
   * `edit` with `composing: true`, so the page shows it laid out where it
   * will stand, and the end is one more with `composing: false`. `'commit'`:
   * only the end is told, as one edit, and the viewer draws the composed
   * text at the caret meanwhile; for a host that shares its text with
   * others and keeps unfinished compositions out of it.
   */
  composition?: 'steps' | 'commit';
  /**
   * What takes the text. `'auto'` (the default): an `EditContext` where
   * the browser has one (Chrome and Edge from 121), else an editable
   * element out of sight. `'element'`: always the element.
   */
  inputSurface?: 'auto' | 'element';
}

/**
 * Something the person did to the text. `inputType` is the name the Input
 * Events specification gives it: `insertText`, `insertParagraph`,
 * `insertLineBreak`, `insertReplacementText`, `insertFromPaste`,
 * `insertFromDrop`, `insertCompositionText`, `insertFromComposition`,
 * `deleteContentBackward`, `deleteContentForward`, `deleteWordBackward`,
 * `deleteWordForward`, `deleteSoftLineBackward`, `deleteSoftLineForward`,
 * `deleteByCut`, `formatBold`, `formatItalic`, `historyUndo`,
 * `historyRedo`, and whatever else the browser sends. The event has the
 * shape `applyEdit` of `postext-viewer/markdown` takes.
 *
 * `preventDefault()` says the host refused it: a cut then leaves the
 * clipboard alone, and a composition is ended.
 */
export interface ViewerEditEvent extends ViewerCancelable {
  inputType: string;
  /**
   * The Markdown the edit replaces: the selection, or from the caret the
   * unit a delete takes (a character, a word, as far as the edge of the
   * line as the page breaks it), or the text a composition has put so
   * far. While the host's text is ahead of the pages
   * (`setPendingSelection`) the unit of a delete is not known from the
   * page: the range is then the caret alone, and `applyEdit` takes the
   * unit from the text.
   */
  range: TextRange;
  /** The text typed or composed. Absent where the edit brings none, and
   *  for a paste or a drop, whose data is in `dataTransfer`. */
  text?: string;
  /** The clipboard's or the drag's data (a paste, a drop). Read it inside
   *  the listener: the browser empties it afterwards. */
  dataTransfer?: DataTransfer | null;
  /** A composition is under way and this is a state of it, to be replaced
   *  by the next. */
  composing: boolean;
  /** The selection the range was worked out from: the one the viewer
   *  shows, or the host's own while its text is ahead. */
  selection: ViewerCaret;
  /** The host's text is ahead of the pages (`setPendingSelection`). */
  pending: boolean;
  originalEvent?: Event;
}

export interface ViewerEditEvents {
  /** The person typed, deleted, pasted, cut, composed or asked for a
   *  format or for the history (`editable`). */
  edit: ViewerEditEvent;
}

export interface ViewerEditing {
  /** Whether the pages take text now (`editable`). */
  readonly editable: boolean;
  /**
   * The host applied an edit to its text and the layout of it is on its
   * way: `selection` is the selection in the host's text. Until the next
   * `setDocument` (or null here) edits are told against that selection,
   * and the keys that move the caret wait for the pages they move on. A
   * host whose layout arrives within the same task has no use for it.
   */
  setPendingSelection(selection: TextRange | CaretInput | null): void;
}
