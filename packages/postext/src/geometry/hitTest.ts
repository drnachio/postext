// What lies under a pixel of a page: a design image, a reference, a link,
// a segment or a page target (#1276: split out of geometry.ts).
import { type VDTDocument, pageToFlow, flowToPage, resourceBlockToLocal } from '../vdt.js';
import { blockFrameMatrix, intoBlockSpace, blockPointShown } from './frameSpace.js';
import { type ResourceLocation, findResourceLocation, resourceBlocksOnPage, segmentInResourceLines, segmentInBlockLine } from './placement.js';
import type { VDTSegment, VDTBlock } from './segmentText.js';

/**
 * Hit-test a `:ref` segment at page-space pixel coordinates. Checks body-text
 * blocks plus resource captions / table cells (including float bands).
 * Returns the referenced resource id, or null when the click isn't on a ref.
 */
type VDTPageOf = VDTDocument['pages'][number];
type DesignSlotOf = NonNullable<VDTPageOf['openerBand']>;

/**
 * The image a design slot draws under a page pixel — an opener band's cover
 * picture, a header logo, an advanced heading design's plate — as the blob
 * id the block was resolved to, or null when none is there. Slots paint in
 * order (in-column overlays, then the opener band, header and footer) and
 * later blocks over earlier ones, so the last hit wins. The point is on the
 * sheet: on a vertical page it is turned into the flow frame for every slot
 * but the header and the footer.
 */
export function designImageFileIdAtPixel(
  doc: VDTDocument,
  pageIndex: number,
  xPage: number,
  yPage: number,
): string | null {
  const page = doc.pages[pageIndex];
  if (!page) return null;
  const slots: DesignSlotOf[] = [];
  const flow = pageToFlow(page, xPage, yPage);
  // An overlay is painted in its block's composed frame, if any (#910).
  const inFrame = new Map<DesignSlotOf, { x: number; y: number }>();
  for (const b of doc.blocks) {
    if (b.pageIndex !== pageIndex || !b.designOverlay) continue;
    slots.push(b.designOverlay);
    const m = blockFrameMatrix(page, b.id);
    if (m) inFrame.set(b.designOverlay, intoBlockSpace(m, flow.x, flow.y));
  }
  if (page.openerBand) slots.push(page.openerBand);
  const sheetSlots = new Set<DesignSlotOf>();
  if (page.header) { slots.push(page.header); sheetSlots.add(page.header); }
  if (page.footer) { slots.push(page.footer); sheetSlots.add(page.footer); }
  let hit: string | null = null;
  for (const slot of slots) {
    const { x, y } = sheetSlots.has(slot) ? { x: xPage, y: yPage } : inFrame.get(slot) ?? flow;
    for (const block of slot.blocks) {
      if (block.kind !== 'image') continue;
      const r = block.bbox;
      if (x >= r.x && x <= r.x + r.width && y >= r.y && y <= r.y + r.height) hit = block.fileId;
    }
  }
  return hit;
}

export function refResourceIdAtPixel(
  doc: VDTDocument,
  pageIndex: number,
  xPage: number,
  yPage: number,
): string | null {
  const seg = segmentAtPixel(doc, pageIndex, xPage, yPage);
  return seg && !seg.refAnchor ? seg.refResourceId ?? null : null;
}

/** What a click on a linked segment goes to (#265): a resource or an
 *  anchor a `:ref` names (with the book page the anchor landed on, when
 *  known), a footnote's note, a book page (an index page number) or a URL
 *  (a Markdown link). */
export type LinkTarget =
  | { kind: 'resource'; id: string }
  | { kind: 'anchor'; id: string; pageIndex?: number }
  | { kind: 'footnote'; id: string }
  | { kind: 'page'; pageIndex: number }
  | { kind: 'url'; href: string };

/** Turn a validated link string into a {@link LinkTarget} (#1948). */
function hrefToLinkTarget(doc: VDTDocument, href: string): LinkTarget {
  if (href.startsWith('#') && href.length > 1) {
    const id = decodeURIComponent(href.slice(1));
    if (!doc.anchors?.some((a) => a.id === id) && findResourceLocation(doc, id)) return { kind: 'resource', id };
    return { kind: 'anchor', id };
  }
  return { kind: 'url', href };
}

/** Hit-test linked design blocks (header, footer, opener, composed decoration,
 *  block overlays) and linked pictures (figures and table cell images) at
 *  page-space pixel coordinates (#1948). */
function linkedBlockHrefAtPixel(
  doc: VDTDocument,
  pageIndex: number,
  xPage: number,
  yPage: number,
): string | null {
  const page = doc.pages[pageIndex];
  if (!page) return null;
  // `linkTargetAtPixel` receives flow coordinates (matching `segmentAtPixel`);
  // sheet-space slots (`header`, `footer`, composed decoration) map back via `flowToPage`.
  const sheet = flowToPage(page, xPage, yPage);
  let hit: string | null = null;
  // Linked resource images (figures and table cell images) sit under overlays/running heads.
  for (const b of resourceBlocksOnPage(doc, pageIndex)) {
    if (b.hidden) continue;
    const rb = b.resourceBlock;
    if (!rb) continue;
    const { x, y } = intoBlockSpace(blockFrameMatrix(page, b.id), xPage, yPage);
    if (!blockPointShown(page, b.id, { x, y })) continue;
    if (x < b.bbox.x || x > b.bbox.x + b.bbox.width || y < b.bbox.y || y > b.bbox.y + b.bbox.height) continue;
    const p = resourceBlockToLocal(rb, x, y);
    if (rb.href && (rb.kind === 'bitmap' || rb.kind === 'svg')) {
      const r = rb.bodyRect;
      const bx = (rb.rotation ? 0 : b.bbox.x) + r.x;
      const by = (rb.rotation ? 0 : b.bbox.y) + r.y;
      if (p.x >= bx && p.x <= bx + r.width && p.y >= by && p.y <= by + r.height) hit = rb.href;
    }
    // A diagram's node with a link (#1971), the drawing scaled to the body.
    const nodes = rb.kind === 'diagram' ? rb.score?.diagram?.nodes : undefined;
    const drawn = rb.score?.systems[0];
    if (nodes && drawn && drawn.width > 0) {
      const r = rb.bodyRect;
      const k = r.width / drawn.width;
      const ox = (rb.rotation ? 0 : b.bbox.x) + r.x;
      const oy = (rb.rotation ? 0 : b.bbox.y) + r.y;
      for (const nd of nodes) {
        if (nd.link && p.x >= ox + nd.x * k && p.x <= ox + (nd.x + nd.w) * k && p.y >= oy + nd.y * k && p.y <= oy + (nd.y + nd.h) * k) hit = nd.link;
      }
    }
    if (rb.table) {
      for (const cell of rb.table.cells) {
        const img = cell.image;
        if (!img?.href) continue;
        const r = img.rect;
        if (p.x >= r.x && p.x <= r.x + r.width && p.y >= r.y && p.y <= r.y + r.height) hit = img.href;
      }
    }
  }
  // Design slots in paint order (last hit wins): composed decoration, block
  // overlays, opener band, header, footer.
  const slots: DesignSlotOf[] = [];
  const sheetSlots = new Set<DesignSlotOf>();
  const inFrame = new Map<DesignSlotOf, { x: number; y: number }>();
  if (page.composed?.decoration) { slots.push(page.composed.decoration); sheetSlots.add(page.composed.decoration); }
  for (const b of doc.blocks) {
    if (b.pageIndex !== pageIndex || !b.designOverlay) continue;
    slots.push(b.designOverlay);
    const m = blockFrameMatrix(page, b.id);
    if (m) inFrame.set(b.designOverlay, intoBlockSpace(m, xPage, yPage));
  }
  if (page.openerBand) slots.push(page.openerBand);
  if (page.header) { slots.push(page.header); sheetSlots.add(page.header); }
  if (page.footer) { slots.push(page.footer); sheetSlots.add(page.footer); }
  for (const slot of slots) {
    const { x, y } = sheetSlots.has(slot) ? sheet : inFrame.get(slot) ?? { x: xPage, y: yPage };
    for (const block of slot.blocks) {
      if (!block.href) continue;
      const r = block.bbox;
      if (x >= r.x && x <= r.x + r.width && y >= r.y && y <= r.y + r.height) hit = block.href;
    }
  }
  return hit;
}

/** The link of the segment, design block, or picture at page-space pixel coordinates, or null. */
export function linkTargetAtPixel(
  doc: VDTDocument,
  pageIndex: number,
  xPage: number,
  yPage: number,
): LinkTarget | null {
  const seg = segmentAtPixel(doc, pageIndex, xPage, yPage);
  if (seg) {
    if (seg.refResourceId !== undefined) {
      return seg.refAnchor
        ? { kind: 'anchor', id: seg.refResourceId, ...(seg.refPageIndex !== undefined ? { pageIndex: seg.refPageIndex } : {}) }
        : { kind: 'resource', id: seg.refResourceId };
    }
    if (seg.footnoteId !== undefined) return { kind: 'footnote', id: seg.footnoteId };
    if (seg.pageLink !== undefined) return { kind: 'page', pageIndex: seg.pageLink };
    // A link inside the document (`[see](#sec-intro)`, a citation's
    // `#ref-key`) goes to its anchor.
    if (seg.href !== undefined) return hrefToLinkTarget(doc, seg.href);
  }
  const blockHref = linkedBlockHrefAtPixel(doc, pageIndex, xPage, yPage);
  return blockHref !== null ? hrefToLinkTarget(doc, blockHref) : null;
}

/** Where an anchor or a footnote's note landed in `doc` (#265), or null
 *  when it is not in this document. */
export function findLinkLocation(doc: VDTDocument, target: LinkTarget): ResourceLocation | null {
  if (target.kind === 'resource') return findResourceLocation(doc, target.id);
  if (target.kind === 'anchor') {
    const a = doc.anchors?.find((x) => x.id === target.id);
    return a ? { pageIndex: a.pageIndex, x: a.x, y: a.y } : null;
  }
  if (target.kind === 'footnote') {
    const note = doc.blocks.find((b) => b.footnoteNote === target.id && b.pageIndex >= 0 && !b.hidden);
    return note ? { pageIndex: note.pageIndex, x: note.bbox.x, y: note.bbox.y } : null;
  }
  return null;
}

/** The segment under page-space pixel coordinates: body text, captions and
 *  table cells (float bands included). */
function segmentAtPixel(
  doc: VDTDocument,
  pageIndex: number,
  xPage: number,
  yPage: number,
): VDTSegment | null {
  const candidates: VDTBlock[] = doc.blocks.filter((b) => b.pageIndex === pageIndex && !b.resourceBlock);
  for (const rb of resourceBlocksOnPage(doc, pageIndex)) candidates.push(rb);
  const page = doc.pages[pageIndex];

  for (const b of candidates) {
    if (b.hidden) continue;
    // In the block's composed frame, if any (#910).
    const { x, y } = intoBlockSpace(blockFrameMatrix(page, b.id), xPage, yPage);
    if (!blockPointShown(page, b.id, { x, y })) continue;
    if (x < b.bbox.x || x > b.bbox.x + b.bbox.width) continue;
    if (y < b.bbox.y || y > b.bbox.y + b.bbox.height) continue;
    const rb = b.resourceBlock;
    if (rb) {
      // A rotated block keeps its lines in its upright frame.
      const p = resourceBlockToLocal(rb, x, y);
      const inCaption = segmentInResourceLines(rb.captionLines, p.x, p.y);
      if (inCaption && (inCaption.refResourceId !== undefined || inCaption.href !== undefined)) return inCaption;
      if (rb.table) {
        for (const cell of rb.table.cells) {
          const inCell = segmentInResourceLines(cell.lines, p.x, p.y);
          if (inCell && (inCell.refResourceId !== undefined || inCell.href !== undefined)) return inCell;
        }
      }
      continue;
    }
    for (const line of b.lines) {
      if (y < line.bbox.y || y > line.bbox.y + line.bbox.height) continue;
      const hit = segmentInBlockLine(b, line, x);
      if (hit !== null) return hit;
    }
  }
  return null;
}

/**
 * Hit-test a row of the contents (`:::toc`) at page-space pixel
 * coordinates: the book page index the row points at, or null when the
 * click isn't on a row that knows its page.
 */
export function pageTargetAtPixel(
  doc: VDTDocument,
  pageIndex: number,
  xPage: number,
  yPage: number,
): number | null {
  const page = doc.pages[pageIndex];
  for (const b of doc.blocks) {
    if (b.pageIndex !== pageIndex || b.hidden) continue;
    const target = b.tocEntry?.pageIndex ?? b.tocPart?.pageIndex;
    if (target === undefined) continue;
    const { x, y } = intoBlockSpace(blockFrameMatrix(page, b.id), xPage, yPage);
    if (x < b.bbox.x || x > b.bbox.x + b.bbox.width) continue;
    if (y < b.bbox.y || y > b.bbox.y + b.bbox.height) continue;
    return target;
  }
  return null;
}
