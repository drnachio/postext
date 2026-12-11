/**
 * Clickable links on a Folio book's Canvas pages (#1948): hit-tests inline
 * links, cross-references, contents rows, linked folios / design elements, and
 * linked figures at normalized page points so reading-mode clicks navigate
 * within the book or open external URLs instead of flipping the page.
 */
import { pageToFlow, type VDTDocument } from 'postext';
import { linkTargetAtPixel, findLinkLocation, pageTargetAtPixel, type LinkTarget } from 'postext/geometry';
import type { FolioPagePoint } from '../viewer/types.js';

const SAFE_EXTERNAL_URL = /^(?:https?|mailto|tel|ftp):/i;

/** Convert a normalized point on the trimmed page (0..1) into flow pixels. */
function pagePointToFlow(doc: VDTDocument, point: FolioPagePoint): { x: number; y: number } | null {
  const page = doc.pages[point.page];
  if (!page) return null;
  const inset = Math.max(0, doc.trimOffset);
  const sheetX = inset + point.x * (page.width - 2 * inset);
  const sheetY = inset + point.y * (page.height - 2 * inset);
  return pageToFlow(page, sheetX, sheetY);
}

/** Resolve what a click at `point` would navigate to, or null when nothing
 *  actionable lies there (or its target is outside `doc`). */
export function resolveFolioPageLink(doc: VDTDocument, point: FolioPagePoint): { kind: 'page'; pageIndex: number } | { kind: 'url'; href: string } | null {
  const flow = pagePointToFlow(doc, point);
  if (!flow) return null;
  const link: LinkTarget | null = linkTargetAtPixel(doc, point.page, flow.x, flow.y);
  if (link) {
    if (link.kind === 'url') {
      return SAFE_EXTERNAL_URL.test(link.href) ? { kind: 'url', href: link.href } : null;
    }
    if (link.kind === 'page') {
      const local = link.pageIndex - (doc.pageIndexOffset ?? 0);
      return local >= 0 && local < doc.pages.length ? { kind: 'page', pageIndex: local } : null;
    }
    const loc = findLinkLocation(doc, link);
    if (loc) return { kind: 'page', pageIndex: loc.pageIndex };
    if (link.kind === 'anchor' && link.pageIndex !== undefined) {
      const local = link.pageIndex - (doc.pageIndexOffset ?? 0);
      return local >= 0 && local < doc.pages.length ? { kind: 'page', pageIndex: local } : null;
    }
    return null;
  }
  const tocPage = pageTargetAtPixel(doc, point.page, flow.x, flow.y);
  if (tocPage !== null) {
    const local = tocPage - (doc.pageIndexOffset ?? 0);
    return local >= 0 && local < doc.pages.length ? { kind: 'page', pageIndex: local } : null;
  }
  return null;
}

/** Follow a resolved Folio page link, returning true when handled. */
export function followFolioPageLink(
  doc: VDTDocument,
  point: FolioPagePoint,
  goToPage: (pageIndex: number) => void,
): boolean {
  const action = resolveFolioPageLink(doc, point);
  if (!action) return false;
  if (action.kind === 'url') {
    if (typeof window !== 'undefined') window.open(action.href, '_blank', 'noopener,noreferrer');
    return true;
  }
  goToPage(action.pageIndex);
  return true;
}
