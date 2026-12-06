/**
 * `postext-viewer/editor` (#1791): the page editor for hosts that keep
 * Markdown.
 */
export { createPageEditor } from './editor.js';
export { createHistory, groupOf } from './history.js';
export type { History, HistoryState } from './history.js';
export type { PageEditor, PageEditorOptions, PageEditorChange, PageEditorEvents } from './types.js';
