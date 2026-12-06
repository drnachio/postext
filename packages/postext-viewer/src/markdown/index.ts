/**
 * `postext-viewer/markdown` (#1791): edits of the page applied to a
 * chapter's Markdown. Pure string work on the engine's own reading of
 * the text; it needs no viewer and no browser.
 */
export { applyEdit } from './applyEdit.js';
export { escapeText, escapeLine } from './insert.js';
export type { MarkdownEdit, ApplyEditOptions, AppliedEdit } from './types.js';
