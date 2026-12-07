/**
 * The page editor (#1791): a viewer that takes text, a layout of it after
 * each edit, `applyEdit` and a history, for a host that keeps Markdown.
 */
import type { PostextConfig, PostextContent, PrepareFontsOptions, Resource, VDTDocument } from 'postext';
import type { OffsetMap } from 'postext/annotate';
import type { LayoutWorkerHandle } from 'postext/worker';
import type { CaretInput, PostextViewer, ViewerCaret, ViewerOptions } from '../types.js';
import type { ApplyEditOptions, MarkdownEdit } from '../markdown/types.js';
import type { ViewerEditEvent } from '../edit/types.js';

export interface PageEditorOptions {
  /** The chapter's Markdown. */
  markdown: string;
  /** How it is set. Its fonts are the host's to load, as for any layout
   *  (`loadBundleFonts`, the page's `@font-face` rules, a resolver). */
  config: PostextConfig;
  resources?: Resource[];
  /**
   * How the fonts are found (`prepareFonts` of `postext`): a `resolve`
   * that gives the files of the faces nothing on the page declares, more
   * `faces` to load. The editor prepares the fonts on the page and sends
   * their files to its worker before the first layout, after `setConfig`,
   * and again when a character is typed that no text before had (its
   * face may be in another file of the family). Not used with `layout`,
   * whose fonts are the host's.
   */
  fonts?: PrepareFontsOptions;
  /**
   * What lays the text out. Without it the editor starts a layout worker
   * of its own (`createLayoutWorker` of `postext/worker`), prepares the
   * fonts on it and lays each state out from the page before the edit.
   * `worker`: a worker the host already runs. `layout`: a function of the
   * host's (a worker of another kind, `buildDocument` on the page); the
   * content it is given asks for the editing layout (`editing: true`).
   */
  worker?: LayoutWorkerHandle;
  layout?: (content: PostextContent, config: PostextConfig) => Promise<VDTDocument> | VDTDocument;
  /** False: every key waits for its layout. By default a key that leaves
   *  its paragraph on the same lines is laid out on the page's thread and
   *  shown at once (`createLayoutAhead` of `postext`), and the layout that
   *  follows confirms it. Enter, the key that joins two paragraphs (#1843)
   *  and a key that adds or removes a line of its paragraph (#1846) are
   *  laid out ahead too, in their column or by a build of the whole
   *  chapter on the page's thread when that build fits 14 ms. Any other
   *  key is shown by that layout. */
  ahead?: boolean;
  /** The viewer's options, but the document, the Markdown and `editable`,
   *  which are the editor's. */
  viewer?: Omit<ViewerOptions, 'document' | 'markdown' | 'editable' | 'controlledSelection'>;
  /** How typed and pasted text is read (`applyEdit`): as text, escaped
   *  where Markdown would read syntax (the default), or as Markdown. */
  syntax?: ApplyEditOptions['syntax'];
  /** How the layout reads the Markdown, where it differs from the
   *  defaults (`applyEdit`'s `parse`). */
  parse?: ApplyEditOptions['parse'];
  /** Hears each edit before it is applied; `preventDefault()` on it
   *  refuses it, and the text stays as it is. */
  onEdit?: (event: ViewerEditEvent) => void;
  /** Typing and deleting go on in one step of undo while no more than
   *  this passes between two edits, in ms (default 1000). */
  historyGroupMs?: number;
  /** The steps of undo kept (default 500). */
  historyLimit?: number;
}

/** The text changed. */
export interface PageEditorChange {
  markdown: string;
  selection: ViewerCaret | null;
  /** What changed it: an input's name (`insertText`, `formatBold`…),
   *  `historyUndo`, `historyRedo`, or `set` for `setMarkdown`. */
  inputType: string;
  /** Where the offsets of the Markdown before went (`mapOffset` of
   *  `postext/annotate`), for annotations and other carets. */
  map: OffsetMap;
}

export interface PageEditorEvents {
  change: PageEditorChange;
  /** The pages show the text: fired after each layout that catches up
   *  with it. */
  layout: { document: VDTDocument; markdown: string };
  /** A layout failed; the text is kept and the next edit lays out again. */
  error: { error: unknown };
}

export interface PageEditor {
  /** The viewer the pages are in: its zoom, its layers, its events. */
  readonly viewer: PostextViewer;
  readonly markdown: string;
  /** The selection in `markdown` (the viewer's own is in the text its
   *  pages show, which may be an edit behind). */
  readonly selection: ViewerCaret | null;
  readonly canUndo: boolean;
  readonly canRedo: boolean;
  /** Replace the text (a load, a change from outside). The history
   *  starts again unless `history: 'keep'` records it as a step. */
  setMarkdown(markdown: string, options?: { selection?: CaretInput | number | null; history?: 'reset' | 'keep' }): void;
  /** Set the text again with another design or other resources. */
  setConfig(config: PostextConfig, resources?: Resource[]): void;
  /** Apply an edit as if the person had made it: a toolbar's bold is
   *  `{ inputType: 'formatBold', range }`. Without a range, the selection.
   *  False when it changes nothing. */
  apply(edit: Omit<MarkdownEdit, 'range'> & { range?: MarkdownEdit['range'] }): boolean;
  undo(): boolean;
  redo(): boolean;
  /** Resolves once the pages show the text as it is now. */
  settled(): Promise<void>;
  on<K extends keyof PageEditorEvents>(type: K, handler: (event: PageEditorEvents[K]) => void): () => void;
  destroy(): void;
}
