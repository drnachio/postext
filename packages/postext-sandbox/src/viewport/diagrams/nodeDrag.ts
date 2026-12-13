/**
 * Moving a diagram's boxes by hand in the previews (#1972), the pure half:
 * which node of a drawn graph diagram lies under a point of a page, the
 * layout hint a drag makes of it (the node's move in em of the node labels,
 * added to the one it already had), and where that hint is written: the
 * resource's `diagram.nudge` for a diagram kept in the book's resources, or
 * the `nudge` attribute of its fence in the chapter's Markdown. Writing a
 * hint drops the hints of nodes the diagram no longer has.
 *
 * Everything here is in sheet pixels of the page (`VDTPage` coordinates).
 */
import { parseMarkdown, writeNudgeAttr, type DiagramNodeBox, type Resource, type VDTDocument } from 'postext';
import type { ComposedBook } from '../../book/types.js';
import { segmentAtOffset } from '../../book/compose.js';

type VDTBlock = VDTDocument['blocks'][number];
export type DiagramHints = Record<string, { x: number; y: number }>;

/** A node of a diagram on a page: its box on the sheet, and what turns a
 *  move on the sheet into a hint. */
export interface PageDiagramNode {
  resourceId: string;
  /** The resource as the layout read it (its `diagram.nudge` included). */
  resource: Resource;
  node: DiagramNodeBox;
  /** The node's box on the sheet. */
  x: number;
  y: number;
  width: number;
  height: number;
  /** Sheet px of one em of the hints. */
  emPx: number;
  /** Every node id the diagram draws: the hints kept on a write. */
  ids: readonly string[];
}

/** The graph diagrams' nodes on page `pageIndex`, upright ones only. */
export function diagramNodesOnPage(doc: VDTDocument, pageIndex: number): PageDiagramNode[] {
  const page = doc.pages[pageIndex];
  if (!page || page.comic) return [];
  const blocks: VDTBlock[] = [...page.columns.flatMap((c) => c.blocks), ...(page.floats ?? [])];
  const out: PageDiagramNode[] = [];
  const seen = new Set<string>();
  for (const b of blocks) {
    const rb = b.resourceBlock;
    const d = rb?.kind === 'diagram' ? rb.score?.diagram : undefined;
    const drawn = rb?.score?.systems[0];
    if (!rb || !d?.nodes || !d.em || !drawn || !(drawn.width > 0) || rb.rotation || b.hidden || seen.has(b.id)) continue;
    seen.add(b.id);
    const k = rb.bodyRect.width / drawn.width;
    const ox = b.bbox.x + rb.bodyRect.x;
    const oy = b.bbox.y + rb.bodyRect.y;
    const ids = d.nodes.map((n) => n.id);
    for (const node of d.nodes) {
      out.push({
        resourceId: rb.resource.id, resource: rb.resource, node, ids,
        x: ox + node.x * k, y: oy + node.y * k, width: node.w * k, height: node.h * k, emPx: d.em * k,
      });
    }
  }
  return out;
}

/** The node under `(x, y)`, grown by `slop` px; the last drawn wins. */
export function diagramNodeAt(nodes: readonly PageDiagramNode[], x: number, y: number, slop = 0): PageDiagramNode | null {
  for (let i = nodes.length - 1; i >= 0; i--) {
    const n = nodes[i]!;
    if (x >= n.x - slop && x <= n.x + n.width + slop && y >= n.y - slop && y <= n.y + n.height + slop) return n;
  }
  return null;
}

const round2 = (v: number) => Math.round(v * 100) / 100;

/** The hints of the diagram after `hit` is moved `(dx, dy)` sheet px (or
 *  put back, `reset`): the move added to its hint, the hints of nodes the
 *  diagram no longer draws dropped. */
export function hintsAfterMove(hit: PageDiagramNode, dx: number, dy: number, reset = false): DiagramHints {
  const before = hit.resource.diagram?.nudge ?? {};
  const keep = new Set(hit.ids);
  const out: DiagramHints = {};
  for (const [id, h] of Object.entries(before)) if (keep.has(id) && id !== hit.node.id) out[id] = h;
  if (!reset) {
    const was = before[hit.node.id] ?? { x: 0, y: 0 };
    const x = round2(was.x + dx / hit.emPx);
    const y = round2(was.y + dy / hit.emPx);
    if (x !== 0 || y !== 0) out[hit.node.id] = { x, y };
  }
  return out;
}

/** `resource` with `hints` as its layout hints; null when they do not
 *  change. */
export function resourceWithHints(resource: Resource, hints: DiagramHints, now = Date.now()): Resource | null {
  if (!resource.diagram) return null;
  const empty = Object.keys(hints).length === 0;
  if (writeNudgeAttr(hints) === writeNudgeAttr(resource.diagram.nudge ?? {})) return null;
  const rest = { ...resource.diagram };
  delete rest.nudge;
  return { ...resource, diagram: { ...rest, ...(empty ? {} : { nudge: hints }) }, updatedAt: now };
}

/** The edit of a fence's opening line that writes `hints` as its `nudge`
 *  attribute (or takes it away): the text `line` becomes. */
export function fenceLineWithHints(line: string, hints: DiagramHints): string {
  const value = writeNudgeAttr(hints);
  const attr = value ? `nudge="${value}"` : '';
  const brace = /\{([^{}]*)\}\s*$/.exec(line);
  if (brace) {
    const inner = brace[1]!;
    const re = /(^|\s)nudge=(?:"[^"]*"|'[^']*'|\S+)/;
    let next = re.test(inner) ? inner.replace(re, attr ? `$1${attr}` : '') : (attr ? `${inner.trimEnd()}${inner.trim() ? ' ' : ''}${attr}` : inner);
    next = next.replace(/\s{2,}/g, ' ').trim();
    const head = line.slice(0, brace.index).trimEnd();
    return next ? `${head} {${next}}` : head;
  }
  // Attributes written without braces (`mermaid caption="…"`) take it
  // beside them; a bare language, in braces.
  const re = /(\s)nudge=(?:"[^"]*"|'[^']*'|\S+)/;
  if (re.test(line)) return line.replace(re, attr ? `$1${attr}` : '').trimEnd();
  if (!attr) return line;
  return /[=＝]/.test(line) ? `${line.trimEnd()} ${attr}` : `${line.trimEnd()} {${attr}}`;
}

/** Where a diagram fence `resourceId` opens in `book`'s Markdown: its first
 *  line's range (book offsets). Null when no fence makes that resource. */
export function diagramFenceLine(book: ComposedBook, resourceId: string, source?: string): { from: number; to: number } | null {
  const blocks = parseMarkdown(book.markdown);
  const hit = blocks.find((b) => b.diagram?.id === resourceId) ?? (source !== undefined ? blocks.find((b) => b.diagram?.source === source) : undefined);
  if (!hit?.diagram || hit.sourceStart === undefined) return null;
  const from = hit.sourceStart;
  const nl = book.markdown.indexOf('\n', from);
  const to = nl < 0 ? book.markdown.length : nl;
  return { from, to: book.markdown[to - 1] === '\r' ? to - 1 : to };
}

/** The chapter edit that writes `hints` on the fence of `resourceId`, or
 *  null when the fence is not found or its line does not change. */
export function fenceHintsEdit(book: ComposedBook | null, resourceId: string, hints: DiagramHints, source?: string): { chapterId: string; changes: { from: number; to: number; insert: string }[]; baseLength: number } | null {
  if (!book || book.segments.length === 0) return null;
  const at = diagramFenceLine(book, resourceId, source);
  if (!at) return null;
  const line = book.markdown.slice(at.from, at.to);
  const insert = fenceLineWithHints(line, hints);
  if (insert === line) return null;
  const seg = segmentAtOffset(book, at.from);
  if (at.from < seg.start || at.to > seg.end) return null;
  return { chapterId: seg.chapterId, changes: [{ from: at.from - seg.start, to: at.to - seg.start, insert }], baseLength: seg.end - seg.start };
}
