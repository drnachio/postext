// The book cut into BITS pieces (#2005): each `:::part` a part, each
// level-1 heading a chapter (text before a file's first one is a chapter
// without a title), each piece placed in the front matter, the body or
// the back. The chapters before the first numbered one or the first part
// are front matter; a chapter that only holds `:::toc`, `:::index`,
// `:::glossary` or `:::bibliography` is written as that list.

import type { ContentBlock } from '../../parse/types.js';
import type { Node } from '../../word/semantic/blocks.js';
import type { BitsMatter } from './types.js';

/** What a front matter chapter is, when BITS has an element for it. */
export type BitsNamed = 'preface' | 'foreword' | 'dedication';
/** A list the book prints from its marks, entries or works. */
export type BitsList = 'toc' | 'index' | 'glossary' | 'bibliography';

export interface BitsPiece {
  kind: 'chapter' | 'part';
  /** The chapter file it comes from. */
  chapter: number;
  /** A chapter's level-1 heading. */
  heading?: ContentBlock;
  /** A part's `:::part` container. */
  part?: ContentBlock;
  /** The piece's text: a part's own (its divider page's), a chapter's
   *  under its heading. */
  nodes: Node[];
  matter: BitsMatter;
  named?: BitsNamed;
  /** The list the chapter is, when it holds nothing else. */
  list?: BitsList;
  /** The directive of that list (`:::glossary{list=…}` names one). */
  listBlock?: ContentBlock;
}

const QUIET = new Set(['pagebreak', 'columnbreak', 'numbering', 'space', 'terms', 'references']);
const LISTS = new Set<string>(['toc', 'index', 'glossary', 'bibliography']);

const NAMES: Record<BitsNamed, string[]> = {
  preface: ['preface', 'prefacio', 'préface', 'vorwort', 'prefazione', 'prefácio', 'pròleg', 'prólogo', 'prologue', 'prologo', 'prolog'],
  foreword: ['foreword', 'avant-propos', 'geleitwort', 'presentación', 'apresentação', 'presentazione', 'presentació'],
  dedication: ['dedication', 'dedicatoria', 'dédicace', 'widmung', 'dedica', 'dedicatória', 'dedicatòria'],
};

const isDirective = (n: Node): n is { block: ContentBlock } => !('container' in n) && n.block.type === 'directive';

/** Nothing a reader sees: page and column breaks, numbering changes. */
const quiet = (n: Node): boolean => isDirective(n) && QUIET.has(n.block.directiveName ?? '');

/** The named front matter element a chapter maps to: its heading style
 *  (`{style="preface"}`) or its title. */
export function namedOf(heading: ContentBlock | undefined): BitsNamed | undefined {
  if (!heading) return undefined;
  const style = heading.attrs?.style?.toLowerCase();
  const title = heading.text.trim().toLowerCase();
  for (const [name, words] of Object.entries(NAMES) as [BitsNamed, string[]][]) {
    if (style === name || words.includes(title)) return name;
  }
  return undefined;
}

/** The list a chapter is: one list directive and nothing else under its
 *  heading. */
function listOf(nodes: readonly Node[]): { list: BitsList; block: ContentBlock } | undefined {
  const seen = nodes.filter((n) => !quiet(n));
  if (seen.length !== 1 || !isDirective(seen[0]!)) return undefined;
  const b = seen[0].block;
  return LISTS.has(b.directiveName ?? '') ? { list: b.directiveName as BitsList, block: b } : undefined;
}

/** The book's pieces in reading order. `numbered` says whether a
 *  chapter's heading prints a number. */
export function bookPieces(trees: readonly Node[][], numbered: (heading: ContentBlock) => boolean): BitsPiece[] {
  const pieces: BitsPiece[] = [];
  trees.forEach((tree, chapter) => {
    let current: BitsPiece | undefined;
    for (const n of tree) {
      if ('container' in n && n.container.containerName === 'part') {
        pieces.push({ kind: 'part', chapter, part: n.container, nodes: n.children, matter: 'body' });
        current = undefined;
        continue;
      }
      if (!('container' in n) && n.block.type === 'heading' && (n.block.level ?? 1) === 1) {
        current = { kind: 'chapter', chapter, heading: n.block, nodes: [], matter: 'body' };
        pieces.push(current);
        continue;
      }
      if (!current) {
        if (quiet(n)) continue;
        current = { kind: 'chapter', chapter, nodes: [], matter: 'body' };
        pieces.push(current);
      }
      current.nodes.push(n);
    }
  });
  for (const p of pieces) {
    const list = p.kind === 'chapter' ? listOf(p.nodes) : undefined;
    if (list) { p.list = list.list; p.listBlock = list.block; }
    const named = namedOf(p.heading);
    if (named) p.named = named;
  }
  // Front matter: the chapters before the first part or numbered chapter;
  // in a book with neither, the named ones and the contents at its start.
  const main = (p: BitsPiece) => p.kind === 'part' || (!!p.heading && numbered(p.heading));
  const anyMain = pieces.some(main);
  for (const p of pieces) {
    if (main(p)) break;
    if (!anyMain && !p.named && p.list !== 'toc') break;
    p.matter = 'front';
  }
  // Lists after the text: the index, the glossary, the works cited.
  for (const p of pieces) if (p.matter === 'body' && p.list && p.list !== 'toc') p.matter = 'back';
  return pieces;
}
