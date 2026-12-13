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

import type { InlineItem, Node, ParagraphNode } from './model.js';

const isEntry = (node: Node): node is ParagraphNode & { gloss: true } => node.k === 'p' && node.gloss === true;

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

/** The nodes as XHTML, the glossary entries in a row as one list. */
export function nodesWithGlossaries(nodes: readonly Node[], node: (n: Node) => string, inline: (inl: InlineItem[]) => string): string {
  const out: string[] = [];
  for (let i = 0; i < nodes.length; i++) {
    const first = nodes[i]!;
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
