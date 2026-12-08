/**
 * A host painter for some pages only (#1854). `paintPage` paints the pages
 * `paintsPage` answers true for (all of them without it); the viewer
 * paints the rest, after a key by the areas that changed and the lines
 * that moved (#1824, #1848). A page the host paints is painted whole, and
 * no move copies from its painting or onto it: the host may draw anything
 * there. Pure, so it is tested without a browser.
 */
import type { VDTDocument, VDTPage } from 'postext';
import type { ViewerOptions } from './types.js';

type HostOptions = Pick<ViewerOptions, 'paintPage' | 'paintsPage'>;

/** Whether the host paints `page` of `doc` itself. A `paintsPage` that
 *  throws leaves the page to the host, as with no answer. */
export function hostPaints(options: HostOptions, page: VDTPage, doc: VDTDocument, failed?: (error: unknown) => void): boolean {
  if (!options.paintPage) return false;
  if (!options.paintsPage) return true;
  try {
    return options.paintsPage(page, doc) !== false;
  } catch (error) {
    failed?.(error);
    return true;
  }
}

/** Whether a painting may be made over by areas, its moves copied from
 *  the paintings before: neither the painting shown nor the one to make is
 *  the host's. */
export const paintsByAreas = (shownByHost: boolean, nextByHost: boolean): boolean => !shownByHost && !nextByHost;
