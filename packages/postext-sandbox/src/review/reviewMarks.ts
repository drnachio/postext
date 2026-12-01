// The places of a review's open suggestions, marked in a page's overlay
// (never on the page itself): a bar in the margin beside each line their
// text is on, and on the text the change each proposes, struck through,
// with a caret, a tag or a tint (reviewMarkLayout.ts). The lines come
// from the engine's source map (`elementsForSource`); a line set in a
// turned frame or a vertical flow is left unmarked.

import { elementsForSource, type VDTDocument } from 'postext';
import type { SuggestionKind } from '../server/client.js';
import { SVG_NS } from '../viewport/canvas/CanvasPreview/dom.js';
import { rangePieces } from './reviewGeometry.js';
import { pageShapes, REVIEW_COLOR as COLOR, tagColors, type MarkInput, type ReviewShape } from './reviewMarkLayout.js';

/** A range of the document's Markdown to mark, and the change it is. */
export interface PageReviewRange {
  from: number;
  to: number;
  selected: boolean;
  kind: SuggestionKind;
  text: string;
}

const TINT = 'rgba(194, 65, 12, 0.12)';

function groupOf(overlay: SVGSVGElement): SVGGElement {
  let g = overlay.querySelector<SVGGElement>('g[data-role="review"]');
  if (!g) {
    g = document.createElementNS(SVG_NS, 'g');
    g.dataset.role = 'review';
    // Under the selection and the caret.
    overlay.insertBefore(g, overlay.firstChild);
  }
  return g;
}

/** A box of a review mark, in page px. */
export interface ReviewBox {
  x: number;
  y: number;
  width: number;
  height: number;
  fill: string;
}

/** What a page's overlay draws for the review. */
export interface PageReviewMarks {
  boxes: ReviewBox[];
  shapes: ReviewShape[];
}

/** The marks to draw for `ranges`, by page: a margin bar per line (wider
 *  for the selected range), and the change on the text; where the text
 *  cannot be measured, the selected range's lines tinted instead. */
export function reviewBoxes(doc: VDTDocument, ranges: readonly PageReviewRange[]): Map<number, PageReviewMarks> {
  const out = new Map<number, PageReviewMarks>();
  const at = (pageIndex: number) => {
    let marks = out.get(pageIndex);
    if (!marks) out.set(pageIndex, (marks = { boxes: [], shapes: [] }));
    return marks;
  };
  const inputs = new Map<number, MarkInput[]>();
  for (const r of ranges) {
    const pages = rangePieces(doc, r.from, r.to);
    for (const { pageIndex, pieces } of pages) {
      const list = inputs.get(pageIndex) ?? [];
      list.push({ kind: r.kind, text: r.text, selected: r.selected, pieces });
      inputs.set(pageIndex, list);
    }
    const end = r.to > r.from ? r.to : r.from + 1;
    for (const m of elementsForSource(doc, r.from, end)) {
      const page = doc.pages[m.pageIndex];
      const rect = m.element.rect;
      if (!page || m.element.level !== 'line' || !rect || m.element.flow || m.element.rotate) continue;
      const unit = page.width / 600;
      const boxes = at(m.pageIndex).boxes;
      const width = unit * (r.selected ? 3 : 2);
      boxes.push({ x: Math.max(0, rect.x - unit * 6 - (width - unit * 2)), y: rect.y, width, height: rect.height, fill: COLOR });
      if (r.selected && !pages.some((p) => p.pageIndex === m.pageIndex)) boxes.push({ x: rect.x, y: rect.y, width: rect.width, height: rect.height, fill: TINT });
    }
  }
  for (const [pageIndex, marks] of inputs) {
    const page = doc.pages[pageIndex];
    if (page) at(pageIndex).shapes = pageShapes(marks, page.width);
  }
  return out;
}

function svg<K extends keyof SVGElementTagNameMap>(name: K, attrs: Record<string, string | number>): SVGElementTagNameMap[K] {
  const el = document.createElementNS(SVG_NS, name);
  for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, String(v));
  return el;
}

function drawShape(g: SVGGElement, s: ReviewShape): void {
  switch (s.type) {
    case 'rect':
      g.appendChild(svg('rect', { x: s.x, y: s.y, width: s.width, height: s.height, fill: s.fill }));
      return;
    case 'line':
      g.appendChild(svg('line', { x1: s.x1, y1: s.y1, x2: s.x2, y2: s.y2, stroke: COLOR, 'stroke-width': s.width, 'stroke-linecap': 'round' }));
      return;
    case 'caret': {
      // ‸ under the line's baseline, its point at the insertion.
      const h = s.size;
      g.appendChild(svg('path', { d: `M ${s.x - h / 2} ${s.y + h} L ${s.x} ${s.y} L ${s.x + h / 2} ${s.y + h}`, fill: 'none', stroke: COLOR, 'stroke-width': s.width * 1.4, 'stroke-linejoin': 'round', 'stroke-linecap': 'round' }));
      return;
    }
    case 'tag': {
      const { ground, ink } = tagColors(s.selected);
      const r = s.fontSize * 0.25;
      g.appendChild(svg('rect', { x: s.x, y: s.y, width: s.width, height: s.height, rx: r, ry: r, fill: ground, stroke: COLOR, 'stroke-width': s.fontSize * (s.selected ? 0.1 : 0.06) }));
      const text = svg('text', { x: s.x + s.fontSize * 0.4, y: s.y + s.height * 0.72, 'font-size': s.fontSize, fill: ink, 'font-family': 'ui-sans-serif, system-ui, sans-serif', 'font-weight': s.selected ? 600 : 400 });
      text.textContent = s.text;
      g.appendChild(text);
      return;
    }
  }
}

/** Draw (or clear, with none) the review marks of a page overlay. */
export function drawReviewMarks(overlay: SVGSVGElement, marks: PageReviewMarks | undefined): void {
  const existing = overlay.querySelector<SVGGElement>('g[data-role="review"]');
  if (!marks || (marks.boxes.length === 0 && marks.shapes.length === 0)) {
    if (existing) while (existing.firstChild) existing.removeChild(existing.firstChild);
    return;
  }
  const g = existing ?? groupOf(overlay);
  while (g.firstChild) g.removeChild(g.firstChild);
  for (const b of marks.boxes) g.appendChild(svg('rect', { x: b.x, y: b.y, width: b.width, height: b.height, fill: b.fill }));
  for (const s of marks.shapes) drawShape(g, s);
}
