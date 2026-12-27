// The links runs carry.

import type { VDTLineSegment } from 'postext';
import type { LinkTarget } from '../model.js';
import type { InlineContext } from './context.js';

export function authoredLink(href: string): LinkTarget {
  if (href.startsWith('#') && href.length > 1) {
    let id = href.slice(1);
    try { id = decodeURIComponent(id); } catch { /* Keep it as written. */ }
    return id.startsWith('ref-') ? { kind: 'cite', id } : id.startsWith('gls-') ? { kind: 'gloss', id } : { kind: 'anchor', id };
  }
  return { kind: 'url', href };
}

/** The link a segment carries: a `:ref` to a resource or an anchor, a
 *  Markdown link (`#id` being an anchor of the book), a footnote marker,
 *  an index page number. */
export function linkOf(seg: VDTLineSegment, ctx: InlineContext): LinkTarget | undefined {
  if (seg.refResourceId !== undefined) {
    return seg.refAnchor ? { kind: 'anchor', id: seg.refResourceId } : { kind: 'resource', id: seg.refResourceId };
  }
  if (seg.href !== undefined) return authoredLink(seg.href);
  if (seg.footnoteId !== undefined) return { kind: 'note', doc: ctx.doc, id: seg.footnoteId, first: ctx.noteRef(seg.footnoteId) };
  if (seg.pageLink !== undefined) return { kind: 'page', bookIndex: seg.pageLink };
  return undefined;
}

export function linkKey(link: LinkTarget | undefined): string {
  if (!link) return '';
  switch (link.kind) {
    case 'url': return `u:${link.href}`;
    case 'anchor': return `a:${link.id}`;
    case 'cite': return `c:${link.id}`;
    case 'gloss': return `g:${link.id}`;
    case 'resource': return `r:${link.id}`;
    case 'note': return `n:${link.doc}:${link.id}:${link.first ? 1 : 0}`;
    case 'page': return `p:${link.bookIndex}`;
  }
}
