/**
 * Office-printer margin (#2415): what an office laser or inkjet printer
 * would leave unprinted or clip. Such a printer does not trim: it cannot
 * put ink within a few millimetres of the sheet's edge (6.35–9 mm on most
 * models), so a PDF laid out with tight margins loses its running heads,
 * folios, rules or the ends of its lines there.
 *
 * Opt-in: it runs only when `print.preflight.minOfficeMargin` is set, and
 * reports, once per page for each element and part, the one nearest the
 * edge of the trimmed page. `preflightDocument` runs it with the other
 * checks; a host whose book is not set up for press calls it alone.
 */

import type { ResolvedPrintConfig } from '../types.js';
import type { BoundingBox, VDTBlock, VDTDesignSlot, VDTDocument } from '../vdt.js';
import type { OfficeMarginElement, OfficeMarginPart, PreflightIssue } from './preflightIssues.js';
import { resolvePrintConfig } from '../defaults/output/print.js';
import { dimensionToPx } from '../units.js';

const MM_PER_IN = 25.4;
type Edge = 'top' | 'right' | 'bottom' | 'left';

/** The elements that only decorate: their fills and pictures bleeding off
 *  the page are a design choice, reported as information. */
const DESIGN: ReadonlySet<OfficeMarginElement> = new Set(['header', 'footer', 'openerBand', 'lineNumbers', 'decoration', 'overlay']);

function isTransparent(color: string | undefined): boolean {
  if (!color) return true;
  const c = color.trim().toLowerCase();
  return c === 'transparent' || /^#[0-9a-f]{6}00$/.test(c) || /^#[0-9a-f]{3}0$/.test(c);
}

interface Found {
  d: number;
  edge: Edge;
  rect: BoundingBox;
  text?: string;
  elementId?: string;
  sourceStart?: number;
  sourceEnd?: number;
}

/** Elements closer than `print.preflight.minOfficeMargin` to the edge of
 *  the page. Empty when the margin is unset or preflight is off. */
export function officeMarginIssues(doc: VDTDocument, options: { print?: ResolvedPrintConfig } = {}): PreflightIssue[] {
  const print = options.print ?? doc.config.print ?? resolvePrintConfig();
  const pf = print.preflight;
  if (!pf.enabled || !pf.minOfficeMargin || pf.minOfficeMargin.value <= 0) return [];
  const dpi = doc.config.page.dpi;
  const marginPx = dimensionToPx(pf.minOfficeMargin, dpi);
  const toMm = (px: number) => Math.round(((px / dpi) * MM_PER_IN) * 10) / 10;
  const offset = doc.pageIndexOffset ?? 0;
  const trimOffset = doc.trimOffset ?? 0;
  const out: PreflightIssue[] = [];

  for (const page of doc.pages) {
    // A page of a reflowing frame has no sheet edge.
    if (page.flow) continue;
    const trim: BoundingBox = { x: trimOffset, y: trimOffset, width: page.width - 2 * trimOffset, height: page.height - 2 * trimOffset };
    const worst = new Map<string, Found & { element: OfficeMarginElement; part: OfficeMarginPart }>();
    const note = (element: OfficeMarginElement, part: OfficeMarginPart, rect: BoundingBox | undefined, extra: Omit<Found, 'd' | 'edge' | 'rect'> = {}) => {
      if (!rect || !(rect.width > 0 || rect.height > 0)) return;
      // Wholly off the trimmed page (in the bleed): nothing of it prints.
      if (rect.x + rect.width <= trim.x || rect.y + rect.height <= trim.y || rect.x >= trim.x + trim.width || rect.y >= trim.y + trim.height) return;
      const gaps: Array<[number, Edge]> = [
        [rect.y - trim.y, 'top'],
        [trim.x + trim.width - (rect.x + rect.width), 'right'],
        [trim.y + trim.height - (rect.y + rect.height), 'bottom'],
        [rect.x - trim.x, 'left'],
      ];
      let [d, edge] = gaps[0]!;
      for (const [g, e] of gaps) if (g < d) [d, edge] = [g, e];
      if (d >= marginPx - 1e-6) return;
      const key = `${element}|${part}`;
      const before = worst.get(key);
      if (!before || d < before.d) worst.set(key, { element, part, d, edge, rect, ...extra });
    };
    const source = (start: number | undefined, end: number | undefined) =>
      start !== undefined ? { sourceStart: start, ...(end !== undefined ? { sourceEnd: end } : {}) } : {};

    const checkSlot = (slot: VDTDesignSlot | undefined, element: OfficeMarginElement) => {
      for (const b of slot?.blocks ?? []) {
        const id = b.elementId !== undefined ? { elementId: b.elementId } : {};
        if (b.kind === 'text') {
          const shown = b.lines.map((l) => l.text).join(' ').trim();
          if (shown) note(element, 'text', b.bbox, { text: shown.slice(0, 40), ...id, ...source(b.sourceStart, b.sourceEnd) });
        } else if (b.kind === 'rule') {
          if (b.thicknessPx > 0 && !isTransparent(b.color)) note(element, 'rule', b.bbox, id);
        } else if (b.kind === 'box') {
          const sides = b.box.borderSides;
          const border = sides
            ? [sides.top, sides.right, sides.bottom, sides.left].some((s) => s && s.widthPx > 0 && !isTransparent(s.color))
            : b.box.borderWidthPx > 0 && !isTransparent(b.box.borderColor);
          if (border) note(element, 'rule', b.bbox, id);
          else if (!isTransparent(b.box.backgroundColor)) note(element, 'box', b.bbox, id);
        } else if (b.kind === 'image') {
          note(element, 'image', b.bbox, id);
        } else if (b.kind === 'path') {
          if (b.stroke && b.stroke.widthPx > 0 && !isTransparent(b.stroke.color)) note(element, 'rule', b.bbox, id);
          else if (b.fill && !isTransparent(b.fill)) note(element, 'path', b.bbox, id);
        } else if (b.kind === 'pathGroup') {
          note(element, 'path', b.bbox, id);
        }
      }
    };

    const checkBlock = (block: VDTBlock, element: OfficeMarginElement) => {
      if (block.hidden) return;
      // A block drawn by its design paints that design only.
      if (block.designOverlay) {
        checkSlot(block.designOverlay, 'overlay');
        return;
      }
      const src = source(block.sourceStart, block.sourceEnd);
      const rb = block.resourceBlock;
      if (rb) {
        note('figure', rb.table ? 'table' : 'image', block.bbox, { ...(rb.resource?.id !== undefined ? { elementId: rb.resource.id } : {}), ...src });
        return;
      }
      for (const line of block.lines) {
        const text = line.text.trim();
        if (text) note(element, 'text', line.bbox, { text: text.slice(0, 40), ...src });
      }
    };

    for (const column of page.columns) for (const block of column.blocks) checkBlock(block, 'text');
    for (const block of page.floats ?? []) checkBlock(block, 'text');
    for (const block of page.marginNotes ?? []) checkBlock(block, 'marginNote');
    checkSlot(page.header, 'header');
    checkSlot(page.footer, 'footer');
    checkSlot(page.openerBand, 'openerBand');
    checkSlot(page.lineNumbers, 'lineNumbers');
    checkSlot(page.composed?.decoration, 'decoration');

    for (const f of worst.values()) {
      const decorative = DESIGN.has(f.element) && (f.part === 'box' || f.part === 'image' || f.part === 'path');
      out.push({
        kind: 'officeMargin',
        severity: decorative ? 'info' : 'warning',
        pageIndex: page.index + offset,
        rect: f.rect,
        element: f.element,
        part: f.part,
        edge: f.edge,
        distanceMm: toMm(Math.max(0, f.d)),
        marginMm: toMm(marginPx),
        ...(f.text !== undefined ? { text: f.text } : {}),
        ...(f.elementId !== undefined ? { elementId: f.elementId } : {}),
        ...(f.sourceStart !== undefined ? { sourceStart: f.sourceStart, ...(f.sourceEnd !== undefined ? { sourceEnd: f.sourceEnd } : {}) } : {}),
      });
    }
  }
  return out;
}
