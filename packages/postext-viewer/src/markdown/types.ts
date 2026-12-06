/**
 * What `applyEdit` takes and answers (#1791).
 */
import type { CaretAffinity, ParseOptions, TextRange } from 'postext';
import type { OffsetMap, TextEdit } from 'postext/annotate';

/**
 * What a person did, as the viewer's `edit` event tells it: the kind of
 * input by its name in the Input Events specification, the range of the
 * Markdown it replaces, and the text it brings.
 */
export interface MarkdownEdit {
  /** `insertText`, `insertParagraph`, `insertLineBreak`,
   *  `deleteContentBackward`, `insertFromPaste`, `formatBold`… */
  inputType: string;
  /** The Markdown the edit replaces: the selection, or the unit a delete
   *  takes (from the caret place before to the caret, for a Backspace). */
  range: TextRange;
  /** The text typed, composed or pasted. */
  text?: string;
  /** Read for its `text/plain` when `text` is not given (a paste, a drop). */
  dataTransfer?: Pick<DataTransfer, 'getData'> | null;
}

export interface ApplyEditOptions {
  /**
   * How typed and pasted text is read. `'text'` (the default): as the
   * characters it is made of, escaped wherever Markdown would read them
   * as syntax, so that an asterisk typed shows as an asterisk. `'markdown'`:
   * as Markdown, written into the file as it comes, for writers who type
   * the syntax themselves.
   */
  syntax?: 'text' | 'markdown';
  /** How the host's layout reads the Markdown, where it differs from the
   *  defaults (`fences`, `indentedCode`, `scores`, `plusUnderline`). The
   *  editing layout is always asked for. */
  parse?: Omit<ParseOptions, 'editing'>;
}

/** The Markdown after an edit. */
export interface AppliedEdit {
  markdown: string;
  /** Where the caret stands afterwards, as the viewer takes it
   *  (`setDocument`'s `caret`). */
  selection: { anchor: number; focus: number; affinity: CaretAffinity };
  /** The change as replacements of the Markdown before it, in order. */
  edits: TextEdit[];
  /** Where the offsets of the Markdown before the edit went: the shape
   *  `mapOffset` of `postext/annotate` reads, for other carets and for
   *  annotations. */
  map: OffsetMap;
}
