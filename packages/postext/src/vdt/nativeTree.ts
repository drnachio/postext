// What a document tree of the native engine lacks to be a VDTDocument,
// put in without reading the settings: the layout worker's client builds
// its documents here, and it does not carry the layout pipeline.
import type { ResolvedConfig, VDTDocument } from './document.js';
import type { VDTBlock } from './blocks.js';
import type { VDTPage } from './pages.js';
import { SOURCE_KEYS, placeAfter } from '../pipeline/build/passMade.js';
import { decodeCompactValue } from './compact.js';

/** The blocks of `pages` in reading order: those of the columns of each
 *  page, then its notes and the boxes apart from them. A figure in a band
 *  is only in its page. */
function documentBlocks(pages: readonly VDTPage[]): VDTBlock[] {
  return pages.flatMap((page) => [
    ...page.columns.flatMap((column) => column.blocks),
    ...(page.floats ?? []).filter((block) => block.type !== 'resource'),
  ]);
}

type Tree = Omit<VDTDocument, 'config' | 'blocks'>;

/** The document of the bytes of `documentTree()`, with its settings. */
export function documentOfTree(bytes: Uint8Array, config: ResolvedConfig): VDTDocument {
  const tree = decodeCompactValue(bytes) as Tree;
  if (!Array.isArray(tree?.pages)) throw new TypeError('expected the bytes of documentTree()');
  return { ...tree, config, blocks: documentBlocks(tree.pages) };
}

/** The places in the source that a native page has besides those of a page
 *  of `buildDocument`: the heading of a contents row and the anchor of a
 *  label. */
const PLACES: ReadonlySet<string> = new Set([...SOURCE_KEYS, 'headingSource', 'atSource']);

/** Put the places in the source of `value` where `moves` leave them. No
 *  two members of a native tree are one object. */
function movePlaces(value: unknown, moves: readonly { at: number; delta: number }[], place: boolean): void {
  if (typeof value !== 'object' || value === null) return;
  const object = value as Record<string, unknown>;
  for (const key in object) {
    const member = object[key];
    const here = place || PLACES.has(key);
    if (typeof member === 'number') {
      if (here) object[key] = placeAfter(member, moves);
    } else if (here || key !== 'segments') movePlaces(member, moves, here);
  }
}

/**
 * The document of the bytes of `treeChanges()`, from `base`, the document
 * of the reading before. `base` is used up: the pages that did not change
 * are now of the new document, their places in the source moved.
 */
export function documentOfChanges(bytes: Uint8Array, base: VDTDocument, config: ResolvedConfig): VDTDocument {
  const { moves, ...tree } = decodeCompactValue(bytes) as Omit<Tree, 'pages'> & { pages: (number | VDTPage)[]; moves?: { at: number; delta: number }[] };
  const shifts = (moves ?? []).filter((move) => move.delta !== 0);
  const pages = tree.pages.map((page) => {
    if (typeof page !== 'number') return page;
    const kept = base.pages[page];
    if (!kept) throw new TypeError('treeChanges() names a page that the document does not have');
    if (shifts.length > 0) movePlaces(kept, shifts, false);
    return kept;
  });
  return { ...tree, pages, config, blocks: documentBlocks(pages) };
}
