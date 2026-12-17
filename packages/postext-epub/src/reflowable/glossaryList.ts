// A printed glossary in the reflowable EPUB (#1988): the entries of a
// `:::glossary` in a row, each a paragraph of the model (`ParagraphNode.gloss`),
// are written as one definition list in a glossary section,
//
//   <section epub:type="glossary" role="doc-glossary">
//     <dl class="pt-gls">
//       <div><dt epub:type="glossterm" id="…"><dfn>…</dfn></dt><dd epub:type="glossdef">…</dd></div>
//
// the headword (the words `Format.gloss` marks `head`) the term, the rest
// of the entry (definition, pages, see also) its definition. The stylesheet
// sets the two on one line, the turnovers hung, as the print sets them.

import type { VDTBlock } from 'postext';
import type { FileModel, InlineItem, Node, ParagraphNode } from './model.js';

/** Block id prefix of a margin glossary definition (`postext` `MARGIN_NOTE_PREFIX`). */
export const MARGIN_GLOSS_PREFIX = 'gls-margin:';

export interface MarginGlossAnchor {
  index: number;
  top: Node;
  file: FileModel;
}

export interface MarginGlossIndex {
  byTerm: Map<string, MarginGlossAnchor>;
  byPage: Map<number, { y: number; bottom: number; anchor: MarginGlossAnchor }[]>;
}

/** Record a flow block's page geometry and glossary uses for anchoring
 *  `glossary.margin` notes after the paragraph that introduces each term (#2387). */
export function recordMarginGlossAnchors(idx: MarginGlossIndex, block: VDTBlock, anchor: MarginGlossAnchor): void {
  if (block.pageIndex < 0) return;
  let list = idx.byPage.get(block.pageIndex);
  if (!list) {
    list = [];
    idx.byPage.set(block.pageIndex, list);
  }
  list.push({ y: block.bbox.y, bottom: block.bbox.y + block.bbox.height, anchor });
  for (const line of block.lines) {
    for (const seg of line.segments ?? []) {
      const id = seg.gloss?.id;
      if (id !== undefined) {
        const key = `${block.pageIndex}\u0000${id}`;
        if (!idx.byTerm.has(key)) idx.byTerm.set(key, anchor);
      }
    }
  }
}

/** Find the flow anchor for a `gls-margin:<id>#<n>` block: the paragraph on
 *  its page containing a glossary use of `<id>`, else the block on that page
 *  at or above the note's first baseline (#2387). */
export function marginGlossAnchor(idx: MarginGlossIndex, block: VDTBlock): MarginGlossAnchor | undefined {
  const m = /^gls-margin:(.+)#\d+$/.exec(block.id);
  if (m) {
    const byTerm = idx.byTerm.get(`${block.pageIndex}\u0000${m[1]}`);
    if (byTerm) return byTerm;
  }
  const pageBlocks = idx.byPage.get(block.pageIndex);
  if (!pageBlocks || pageBlocks.length === 0) return undefined;
  const y = block.lines[0]?.baseline ?? block.bbox.y;
  for (const entry of pageBlocks) {
    if (y >= entry.y - 1 && y <= entry.bottom + 1) return entry.anchor;
  }
  let best: { y: number; bottom: number; anchor: MarginGlossAnchor } | undefined;
  for (const entry of pageBlocks) {
    if (entry.y <= y) best = entry;
  }
  return (best ?? pageBlocks[pageBlocks.length - 1]!).anchor;
}

const isEntry = (node: Node): node is ParagraphNode & { gloss: true } => node.k === 'p' && node.gloss === true;
const isMarginGloss = (node: Node): node is ParagraphNode & { marginGloss: true } => node.k === 'p' && node.marginGloss === true;

/** Where the headword of an entry's items ends: past its last word. */
function headEnd(inl: readonly InlineItem[]): number {
  let end = 0;
  inl.forEach((item, i) => {
    if (item.t === 'text' && item.fmt.gloss?.role === 'head') end = i + 1;
  });
  return end;
}

/** One entry as a term and its definition. */
function entryXhtml(node: ParagraphNode, inline: (inl: InlineItem[]) => string): string {
  const end = headEnd(node.inl);
  if (end === 0) return `<div><dd epub:type="glossdef">${inline(node.inl)}</dd></div>`;
  const dir = node.dir ? ` dir="${node.dir}"` : '';
  const id = node.id ? ` id="${node.id}"` : '';
  const rest = node.inl.slice(end);
  return `<div${dir}><dt epub:type="glossterm"${id}>${inline(node.inl.slice(0, end))}</dt>${rest.length > 0 ? `<dd epub:type="glossdef">${inline(rest)}</dd>` : ''}</div>`;
}

/** The nodes as XHTML, printed glossary entries as one definition list and
 *  consecutive margin glossary definitions as one `<aside>` (#1988, #2387). */
export function nodesWithGlossaries(nodes: readonly Node[], node: (n: Node) => string, inline: (inl: InlineItem[]) => string): string {
  const out: string[] = [];
  for (let i = 0; i < nodes.length; i++) {
    const first = nodes[i]!;
    if (isMarginGloss(first)) {
      const notes: string[] = [];
      while (i < nodes.length && isMarginGloss(nodes[i]!)) notes.push(node(nodes[i++]!));
      i--;
      out.push(`<aside class="pt-margin-gloss">\n${notes.join('\n')}\n</aside>`);
      continue;
    }
    if (!isEntry(first)) {
      out.push(node(first));
      continue;
    }
    const entries: string[] = [];
    while (i < nodes.length && isEntry(nodes[i]!)) entries.push(entryXhtml(nodes[i++] as ParagraphNode, inline));
    i--;
    out.push(`<section epub:type="glossary" role="doc-glossary" class="pt-glossary">\n<dl class="pt-gls">\n${entries.join('\n')}\n</dl>\n</section>`);
  }
  return out.join('\n');
}
