// A block's text in braille (#1977): its spans as pieces for the
// translator, with formulas as their cells, note references as numbers in
// parentheses, chips as their words and cross-references as the label the
// print prints.

import type { InlineSpan } from '../parse/types.js';
import { parseInlineSnippetSpans } from '../parse/inlineSnippet.js';
import { numberFieldText } from '../parse/formFields.js';
import { CONUM_CHIP_STYLE } from '../parse/inlineFormatting.js';
import { resourceRefId } from '../pipeline/references/crossRefs.js';
import { chipContextOf, resolveChipSpans } from '../pipeline/text/chips.js';
import { formulaKey } from './math.js';
import type { BrailleContext } from './context.js';
import { translatePieces, type BraillePiece } from './translate.js';
import { resourceRefLabel } from '../word/semantic/engineNumbers.js';

/** The note number of footnote `id` in the chapter, given at its first
 *  reference. */
export function noteNumber(ctx: BrailleContext, id: string): number {
  const notes = ctx.chapter.notes;
  let n = notes.get(id);
  if (n === undefined) {
    n = notes.size + 1;
    notes.set(id, n);
  }
  return n;
}

/** The words that a reference prints. */
export function refText(ctx: BrailleContext, sp: InlineSpan): string {
  const ref = sp.ref!;
  if (ref.text) return ref.text;
  if (ref.anchor) return ctx.headingTitles.get(ref.resourceId) ?? sp.text.replace(/￼/g, '');
  const resourceId = resourceRefId(ref.resourceId, (id) => ctx.resources.has(id));
  if (!ctx.numbers.resources[resourceId]) {
    // One of a type that the book does not have prints no number.
    const typeId = ctx.resources.get(resourceId)?.typeId;
    if (typeId !== undefined && !ctx.numbers.resourceTypes.some((t) => t.id === typeId)) return '?';
    return sp.text.replace(/￼/g, '');
  }
  return resourceRefLabel({ ...ref, resourceId }, ctx.numbers, ctx.resourceList, ctx.resolved);
}

/** Whether `span` is a chip of the text (`:chip[…]`, `:conum[…]`). The
 *  gap of an exercise is a chip too, but its words are the answer, which
 *  the edition must not give away. */
export function hasChipWords(span: InlineSpan): boolean {
  return span.chip !== undefined && span.chip.gap === undefined;
}

/** What a chip is read as, in the emphasis of the text around it (#2801):
 *  its words, the number (or the lines) a code callout prints, and for a
 *  form field its description and its value as the field shows it, as a
 *  tagged PDF has them read. An empty field with no description is read as
 *  its name. */
export function chipSpans(ctx: BrailleContext, sp: InlineSpan): InlineSpan[] {
  let chip = sp.chip!;
  if (chip.style === CONUM_CHIP_STYLE) chip = resolveChipSpans([sp], chipContextOf(ctx.resolved), 16)[0]!.chip!;
  const { field } = chip;
  const words = chip.spans.map((s) => s.text).join('');
  const told = field?.tooltip?.trim();
  const plain = (text: string): InlineSpan => ({ text, bold: false, italic: false });
  let spans = chip.spans;
  if (field && !words.trim()) {
    spans = [plain(told || field.name)];
  } else if (field) {
    const shown = numberFieldText(field, words, ctx.fieldNumbers);
    spans = [...(told ? [plain(`${told}: `)] : []), ...(shown === undefined ? chip.spans : [plain(shown)])];
  }
  return spans.map((s) => ({ ...s, bold: s.bold || sp.bold, italic: s.italic || sp.italic }));
}

/** Spans as the translator's pieces. */
export function piecesOf(ctx: BrailleContext, spans: readonly InlineSpan[]): BraillePiece[] {
  const out: BraillePiece[] = [];
  for (const sp of spans) {
    if (sp.math) {
      out.push({ cells: ctx.math.get(formulaKey(sp.math.tex, false)) ?? '' });
    } else if (sp.footnote) {
      out.push({ text: `(${noteNumber(ctx, sp.footnote.id)})` });
    } else if (sp.ref) {
      out.push({ text: refText(ctx, sp), italic: sp.italic, bold: sp.bold });
    } else if (hasChipWords(sp)) {
      out.push(...piecesOf(ctx, chipSpans(ctx, sp)));
    } else if (sp.tab) {
      out.push({ text: ' ' });
    } else {
      out.push({ text: sp.text, italic: sp.italic, bold: sp.bold });
    }
  }
  return out;
}

/** Spans as cells. */
export function spansCells(ctx: BrailleContext, spans: readonly InlineSpan[], prefix: string | readonly InlineSpan[] = ''): string {
  const pieces = piecesOf(ctx, spans);
  const lead = typeof prefix === 'string' ? (prefix ? [{ text: prefix }] : []) : piecesOf(ctx, prefix);
  return translatePieces([...lead, ...pieces], ctx.translate);
}

/** A snippet of Markdown (a caption, a table cell) as cells. */
export function snippetCells(ctx: BrailleContext, markdown: string, prefix: string | readonly InlineSpan[] = ''): string {
  return spansCells(ctx, parseInlineSnippetSpans(markdown), prefix);
}

/** The TeX of every inline formula of `spans`. */
export function spanFormulas(spans: readonly InlineSpan[], into: { tex: string; display: boolean }[]): void {
  for (const sp of spans) if (sp.math) into.push({ tex: sp.math.tex, display: false });
}
