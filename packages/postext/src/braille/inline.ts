// A block's text in braille (#1977): its spans as pieces for the
// translator, with formulas as their cells, note references as numbers in
// parentheses and cross-references as the label the print prints.

import type { InlineSpan } from '../parse/types.js';
import { parseInlineSnippetSpans } from '../parse/inlineSnippet.js';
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

function refText(ctx: BrailleContext, sp: InlineSpan): string {
  const ref = sp.ref!;
  if (ref.text) return ref.text;
  if (ref.anchor) return ctx.headingTitles.get(ref.resourceId) ?? sp.text.replace(/￼/g, '');
  if (!ctx.numbers.resources[ref.resourceId]) return sp.text.replace(/￼/g, '');
  return resourceRefLabel(ref, ctx.numbers, ctx.resourceList, ctx.resolved);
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
    } else if (sp.tab) {
      out.push({ text: ' ' });
    } else {
      out.push({ text: sp.text, italic: sp.italic, bold: sp.bold });
    }
  }
  return out;
}

/** Spans as cells. */
export function spansCells(ctx: BrailleContext, spans: readonly InlineSpan[], prefix = ''): string {
  const pieces = piecesOf(ctx, spans);
  return translatePieces(prefix ? [{ text: prefix }, ...pieces] : pieces, ctx.translate);
}

/** A snippet of Markdown (a caption, a table cell) as cells. */
export function snippetCells(ctx: BrailleContext, markdown: string, prefix = ''): string {
  return spansCells(ctx, parseInlineSnippetSpans(markdown), prefix);
}

/** The TeX of every inline formula of `spans`. */
export function spanFormulas(spans: readonly InlineSpan[], into: { tex: string; display: boolean }[]): void {
  for (const sp of spans) if (sp.math) into.push({ tex: sp.math.tex, display: false });
}
