import { parseMarkdown } from 'postext';
import { applyEdit } from '../applyEdit.js';
import type { ApplyEditOptions } from '../types.js';

/**
 * A text with the caret written in it: `|` is the caret, and `[`…`]`
 * written as `‹`…`›` a selection. `edit` answers the text after the
 * edit with the caret written the same way.
 */
export function mark(text: string): { markdown: string; start: number; end: number } {
  const a = text.indexOf('‹');
  if (a >= 0) {
    const z = text.indexOf('›') - 1;
    return { markdown: text.replace('‹', '').replace('›', ''), start: a, end: z };
  }
  const at = text.indexOf('|');
  if (at < 0) throw new Error(`no caret in ${JSON.stringify(text)}`);
  return { markdown: text.slice(0, at) + text.slice(at + 1), start: at, end: at };
}

export function show(markdown: string, anchor: number, focus: number): string {
  if (anchor === focus) return markdown.slice(0, focus) + '|' + markdown.slice(focus);
  const a = Math.min(anchor, focus);
  const z = Math.max(anchor, focus);
  return markdown.slice(0, a) + '‹' + markdown.slice(a, z) + '›' + markdown.slice(z);
}

/** Apply an input at the caret (or over the selection) of `text`. */
export function edit(text: string, inputType: string, typed?: string, options?: ApplyEditOptions): string | null {
  const { markdown, start, end } = mark(text);
  const out = applyEdit(markdown, { inputType, range: { start, end }, ...(typed !== undefined ? { text: typed } : {}) }, options);
  return out ? show(out.markdown, out.selection.anchor, out.selection.focus) : null;
}

/** The blocks of a text as a person sees them: `kind: text`. */
export function blocks(text: string): string[] {
  const markdown = text.replace(/[|‹›]/g, '');
  return parseMarkdown(markdown, { editing: true }).map((b) => {
    const kind = b.type === 'heading' ? `h${b.level}` : b.type === 'listItem' ? (b.listKind === 'ordered' ? `${'  '.repeat((b.depth ?? 1) - 1)}ol` : b.listKind === 'task' ? 'task' : `${'  '.repeat((b.depth ?? 1) - 1)}ul`) : b.type === 'blockquote' ? 'quote' : b.type === 'paragraph' ? 'p' : b.type === 'containerStart' ? `<${b.containerName}>` : b.type === 'containerEnd' ? `</${b.containerName}>` : b.type;
    const spans = b.spans.map((s) => (s.bold && s.italic ? `<bi>${s.text}</bi>` : s.bold ? `<b>${s.text}</b>` : s.italic ? `<i>${s.text}</i>` : s.text)).join('');
    return `${kind}: ${b.type === 'code' || !b.spans.length ? b.text : spans}`;
  });
}

/** Type a text one character at a time. */
export function type(text: string, typed: string, options?: ApplyEditOptions): string {
  let now = text;
  for (const ch of typed) {
    const next = ch === '\n' ? edit(now, 'insertParagraph', undefined, options) : edit(now, 'insertText', ch, options);
    if (next === null) throw new Error(`nothing typed for ${JSON.stringify(ch)} in ${JSON.stringify(now)}`);
    now = next;
  }
  return now;
}
