/**
 * `applyEdit` (#1791): what a person did on the page, written into the
 * chapter's Markdown the way a word processor would take it. Enter opens
 * a paragraph, Backspace at the start of one joins it to the one before,
 * an asterisk typed shows as an asterisk.
 */
import type { CaretAffinity } from 'postext';
import { applyEdits } from 'postext/annotate';
import { blockAt, read } from './blocks.js';
import { format, isFormat } from './format.js';
import { escapeLine, insertLineBreak, insertParagraph, insertText } from './insert.js';
import { labelAt, sameLabel } from './label.js';
import { remove } from './labelRemove.js';
import type { RemoveMode, RemoveUnit } from './remove.js';
import { between, settle, type Ctx, type Step } from './settle.js';
import type { AppliedEdit, ApplyEditOptions, MarkdownEdit } from './types.js';

/** A stage of an edit: from a text and a caret to the next. */
type Stage = (markdown: string, caret: number) => Step | null;

/** Lines of plain text coming in at the caret: each line end is an
 *  Enter. A long text goes in at once, its middle lines as paragraphs. */
function textStages(text: string, ctx: Ctx): Stage[] {
  const lines = text.split(/\r\n|\r|\n/);
  const type = (line: string): Stage[] => (line ? [(md, at) => insertText(md, at, line, ctx)] : []);
  const enter: Stage = (md, at) => insertParagraph(md, at, ctx);
  if (lines.length < 4) return lines.flatMap((line, k) => [...(k ? [enter] : []), ...type(line)]);
  const middle = lines.slice(1, -1).map(escapeLine).join('\n\n') + '\n\n';
  const block: Stage = (md, at) => {
    // Only between two paragraphs: elsewhere each line is typed.
    const r = read(md, ctx.parse);
    const b = r.blocks[blockAt(r, at, 'start')];
    if (b?.type !== 'paragraph' || b.verse || r.blocks[r.blocks.indexOf(b) - 1]?.type !== 'paragraph') return null;
    return settle(md, [{ edits: [{ start: b.sourceStart, end: b.sourceStart, text: middle }], caret: { at, bias: 'after', affinity: 'downstream' } }], null, ctx);
  };
  const slow: Stage[] = lines.slice(1, -1).flatMap((line) => [...type(line), enter]);
  return [...type(lines[0]!), enter, (md, at) => block(md, at) ?? run(md, at, slow), ...type(lines[lines.length - 1]!)];
}

/** Run stages one after another; a stage with nothing to do is skipped. */
function run(markdown: string, caret: number, stages: Stage[]): Step | null {
  let step: Step | null = null;
  let text = markdown;
  let at = caret;
  let done = 0;
  for (const stage of stages) {
    const next = stage(text, at);
    if (!next) continue;
    done++;
    step = done === 1 ? next : { ...next, edits: between(markdown, next.markdown) };
    text = next.markdown;
    at = next.caret;
  }
  return step;
}

const DELETES: Record<string, [RemoveMode, RemoveUnit?]> = {
  deleteContentBackward: ['backward', 'character'],
  deleteWordBackward: ['backward', 'word'],
  deleteSoftLineBackward: ['backward'],
  deleteHardLineBackward: ['backward', 'line'],
  deleteContentForward: ['forward', 'character'],
  deleteWordForward: ['forward', 'word'],
  deleteSoftLineForward: ['forward'],
  deleteHardLineForward: ['forward', 'line'],
  deleteContent: ['range'],
  deleteByCut: ['range'],
  deleteByDrag: ['range'],
};

/**
 * Apply an edit to a chapter's Markdown. Answers the Markdown after it,
 * the caret, and how offsets of the text before map to the text after;
 * null when the edit changes nothing (a Backspace at the start of the
 * text, an input type that is not a change of the text, such as
 * `historyUndo`).
 *
 * What each input does, by the block the caret is in:
 *
 * - Text (`insertText`, `insertReplacementText`, `insertFromPaste`,
 *   `insertFromDrop`, `insertFromYank`, `insertCompositionText`,
 *   `insertFromComposition`) replaces the range. A character Markdown
 *   would read as syntax is escaped (`syntax: 'markdown'` writes it as it
 *   comes); each line end of a pasted text is an Enter.
 * - `insertParagraph`: a paragraph is cut in two; a list item opens the
 *   next item, and an empty one leaves the list; a heading keeps what is
 *   before the caret and a paragraph takes the rest; a quotation is cut
 *   in two, and an empty one becomes a paragraph; an empty paragraph that
 *   ends a box (a callout, an exercise) leaves the box; a listing gets a
 *   line.
 * - `insertLineBreak`: a break that stays in the block.
 * - `delete…`: the range goes, marks left closed, and what is left of
 *   its last block joins its first. A range that is the caret alone
 *   takes the unit the input names from the text (a character, a word,
 *   as far as a break or the block's edge; a line of the page only the
 *   viewer knows). A Backspace that takes no text first
 *   turns a list item, a heading or a quotation into a paragraph, then
 *   joins the paragraph to the block before; a Delete that takes none
 *   joins the next block.
 * - `formatBold`, `formatItalic`: the mark on the range, or off it when
 *   all of it has the mark.
 *
 * Among the letters of a chip (`:chip[…]`) or of a word of an exercise's
 * bank (`::bank[…]`) text goes into the brackets and comes out of them
 * by the letter; a chip left with no letter goes whole.
 */
export function applyEdit(markdown: string, edit: MarkdownEdit, options: ApplyEditOptions = {}): AppliedEdit | null {
  const ctx: Ctx = { parse: options.parse, literal: options.syntax === 'markdown' };
  const start = Math.max(0, Math.min(markdown.length, Math.min(edit.range.start, edit.range.end)));
  const end = Math.max(start, Math.min(markdown.length, Math.max(edit.range.start, edit.range.end)));
  const range = { start, end };
  const type = edit.inputType;
  const clear: Stage[] = end > start ? [(md) => remove(md, range, 'range', ctx)] : [];
  let step: Step | null;
  if (type === 'insertParagraph') step = run(markdown, start, [...clear, (md, at) => insertParagraph(md, at, ctx)]);
  else if (type === 'insertLineBreak') step = run(markdown, start, [...clear, (md, at) => insertLineBreak(md, at, ctx)]);
  else if (type.startsWith('insert')) {
    const text = edit.text ?? edit.dataTransfer?.getData('text/plain') ?? '';
    const r = read(markdown, ctx.parse);
    const label = labelAt(r, start);
    // Among the letters of a chip or of a bank's word the text goes in
    // as one line, and takes the place of the letters selected (#1818).
    if (label && text && (end === start || sameLabel(label, labelAt(r, end)))) step = insertText(markdown, start, text, ctx, end);
    else {
      const stages: Stage[] = ctx.literal ? [(md, at) => insertText(md, at, text, ctx)] : textStages(text, ctx);
      step = run(markdown, start, [...clear, ...stages]);
    }
  } else if (DELETES[type]) step = remove(markdown, range, DELETES[type][0], ctx, DELETES[type][1]);
  else if (isFormat(type)) step = format(markdown, range, type, ctx);
  else return null;
  if (!step || step.markdown === markdown) return null;
  const affinity: CaretAffinity = step.affinity;
  return {
    markdown: step.markdown,
    selection: { anchor: step.anchor ?? step.caret, focus: step.caret, affinity },
    edits: step.edits,
    map: applyEdits(markdown, step.edits).map,
  };
}
