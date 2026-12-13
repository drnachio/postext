/**
 * The words of glossary uses in a tagged PDF (#1988). An abbreviation's
 * short form (`VDTLineSegment.gloss`, role `abbr`) is read in a `Span`
 * whose `/E` holds its expansion (PDF 1.7 §14.9.5, PDF/UA-1 §7.9), so a
 * screen reader says the long form; the words of one use, and the spaces
 * between them, share the span. An entry's headword in a printed list
 * (role `head`) is read in its list item's `Lbl` (see
 * `StructureFlow.glossItem`). `/ActualText` is left as it was: it is what
 * the glyphs read as, the expansion what the abbreviation stands for.
 */

import type { VDTLineSegment } from 'postext';
import type { StructElem } from './tagging.js';

/** The `Lbl` of the list item whose `LBody` is `body`, if any. */
function labelOf(body: StructElem | undefined): StructElem | undefined {
  if (body?.type !== 'LBody' || !body.parent) return undefined;
  for (const kid of body.parent.kids) if (kid.kind === 'elem' && kid.elem.type === 'Lbl') return kid.elem;
  return undefined;
}

export class GlossTags {
  private open: { n: number; holder: StructElem; elem: StructElem } | undefined;

  /** `body`: the element the line's text is read in. */
  constructor(private readonly body: StructElem | undefined) {}

  /** The element a word is read in: an abbreviation's `Span` (inside
   *  `holder`, where the word would have gone), a headword's `Lbl`, else
   *  `holder` itself. */
  word(seg: VDTLineSegment, holder: StructElem | undefined): StructElem | undefined {
    const gloss = seg.gloss;
    if (!holder || !gloss || gloss.role === 'dfn') {
      this.open = undefined;
      return holder;
    }
    if (this.open && this.open.n === gloss.n && this.open.holder === holder) return this.open.elem;
    const elem = gloss.role === 'head'
      ? labelOf(this.body) ?? holder
      : gloss.expansion ? holder.child('Span', { expansion: gloss.expansion }) : holder;
    this.open = { n: gloss.n, holder, elem };
    return elem;
  }

  /** The element a word space is read in: the open use's, when the word
   *  after it belongs to the same use; else undefined. */
  space(next: VDTLineSegment | undefined): StructElem | undefined {
    if (!this.open) return undefined;
    if (next?.gloss?.n === this.open.n) return this.open.elem;
    this.open = undefined;
    return undefined;
  }
}
