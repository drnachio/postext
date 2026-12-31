// What a document tree of the native engine lacks to be a VDTDocument,
// put in without reading the settings: the layout worker's client builds
// its documents here, and it does not carry the layout pipeline.
import type { ResolvedConfig, VDTDocument } from './document.js';
import type { VDTBlock } from './blocks.js';
import type { VDTPage } from './pages.js';
import { SOURCE_KEYS, placeAfter } from '../pipeline/build/passMade.js';
import { documentFontFaces, fontFallbacks, type FontFaceLike } from '../fonts/faces.js';
import { baseFontFamily } from '../fonts/figureStyle.js';
import { decodeCompactValue, projectValue } from './compact.js';
import { exposeStories } from './nativeJumps.js';

/** The blocks of `pages` as `buildDocument` lists them: those of the
 *  columns in order, each box apart from them where its content comes, and
 *  the footnotes of all the pages at the end. A figure in a band is only in
 *  its page. */
function documentBlocks(pages: readonly VDTPage[]): VDTBlock[] {
  const blocks: VDTBlock[] = [];
  const notes: VDTBlock[] = [];
  for (const page of pages) {
    const flow = page.columns.flatMap((column) => column.blocks);
    const boxes = new Map<number, VDTBlock[]>();
    let at = 0;
    let frame: VDTBlock['containerId'];
    for (const block of page.floats ?? []) {
      const inside = block.containerId !== undefined;
      if (block.footnoteNote !== undefined) notes.push(block);
      else if (block.type !== 'resource' || inside) {
        // What a box holds follows it.
        if (!inside || block.containerId !== frame) {
          at = flow.findIndex((b) => b.contentIndex! > block.contentIndex!);
          if (at < 0) at = flow.length;
        }
        frame = block.containerId ?? frame;
        const here = boxes.get(at);
        if (here) here.push(block);
        else boxes.set(at, [block]);
      }
    }
    for (let i = 0; i <= flow.length; i++) {
      blocks.push(...boxes.get(i) ?? []);
      if (i < flow.length) blocks.push(flow[i]!);
    }
  }
  return [...blocks, ...notes];
}

/** What `buildDocument` tells of a document after the faces it was set in. */
const AFTER_FACES: ReadonlySet<string> = new Set(['glyphFallback', 'glyphFallbackAt', 'duplicatePageId', 'duplicatePageLabel', 'pageLabelOutOfSequence']);

/** Tell which weights and slants of `doc` were made from another cut of
 *  their family: `faces` are those that the engine had. */
function tellMadeFaces(doc: VDTDocument, faces: readonly FontFaceLike[]): VDTDocument {
  if (faces.length === 0) return doc;
  const asked = documentFontFaces(doc);
  // The figures and the axes of `Lora@onum` are of the files of Lora.
  const named = [...new Set(asked.map(({ family }) => family))].filter((family) => baseFontFamily(family) !== family)
    .flatMap((family) => faces.filter((f) => f.family === baseFontFamily(family)).map((f) => ({ ...f, family })));
  const made = fontFallbacks(asked, [...faces, ...named], { measureWidth: null })
    .filter(({ reason }) => reason === 'synthesized')
    .map(({ family, weight, style, reason }) => ({ kind: 'fontFallback' as const, family, weight, style, reason }));
  if (made.length === 0) return doc;
  const told = doc.contentWarnings ?? [];
  const at = told.findIndex(({ kind }) => AFTER_FACES.has(kind));
  doc.contentWarnings = at < 0 ? [...told, ...made] : [...told.slice(0, at), ...made, ...told.slice(at)];
  return doc;
}

type Tree = Omit<VDTDocument, 'config' | 'blocks'>;

/** The document of the bytes of `documentTree()`, with its settings, laid
 *  out with `faces`. */
export function documentOfTree(
  bytes: Uint8Array, config: ResolvedConfig, faces: readonly FontFaceLike[] = [], originals?: ReadonlyMap<string, string>,
): VDTDocument {
  const tree = projectValue(bytes, originals) as Tree;
  if (!Array.isArray(tree?.pages)) throw new TypeError('expected the bytes of documentTree()');
  if (tree.pendingJumps) exposeStories(tree.pendingJumps, config);
  return tellMadeFaces({ ...tree, config, blocks: documentBlocks(tree.pages) }, faces);
}

/** The places in the source that a native page has besides those of a page
 *  of `buildDocument`: the heading of a contents row and the anchor of a
 *  label. */
const PLACES: ReadonlySet<string> = new Set([...SOURCE_KEYS, 'headingSource', 'atSource']);

type Shift = { at: number; delta: number };

/** Shift source coordinates without touching the shaped segments. The
 *  worker can consume its previous reading. A synchronous caller may
 *  still be painting it, so copy just the paths to shifted fields. */
function movePlaces(value: object, moves: readonly Shift[], place: boolean, preserve: boolean): object {
  const object = value as Record<string, unknown>;
  let output = object;
  for (const key in object) {
    const member = object[key];
    const here = place || PLACES.has(key);
    let next = member;
    if (typeof member === 'number') {
      if (here) next = placeAfter(member, moves);
    } else if (member && typeof member === 'object' && (here || key !== 'segments')) {
      next = movePlaces(member, moves, here, preserve);
    }
    if (member === next) continue;
    if (preserve && output === object) {
      output = Array.isArray(object) ? object.slice() as unknown as typeof object : { ...object };
    }
    output[key] = next;
  }
  return output;
}

/**
 * Read `treeChanges()` against the previous document. By default the
 * worker transfers ownership of retained pages. Set `preserve` to keep
 * simultaneous views of both revisions with their own source positions.
 */
export function documentOfChanges(
  bytes: Uint8Array, base: VDTDocument, config: ResolvedConfig, faces: readonly FontFaceLike[] = [], preserve = false,
): VDTDocument {
  const { moves, ...tree } = decodeCompactValue(bytes) as Omit<Tree, 'pages'> & { pages: (number | VDTPage)[]; moves?: { at: number; delta: number }[] };
  const shifts = (moves ?? []).filter((move) => move.delta !== 0);
  const pages = tree.pages.map((page) => {
    if (typeof page !== 'number') return page;
    const kept = base.pages[page];
    if (!kept) throw new TypeError('treeChanges() names a page that the document does not have');
    return shifts.length > 0 ? movePlaces(kept, shifts, false, preserve) as VDTPage : kept;
  });
  if (tree.pendingJumps) exposeStories(tree.pendingJumps, config);
  return tellMadeFaces({ ...tree, pages, config, blocks: documentBlocks(pages) }, faces);
}
