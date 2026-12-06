// A document sent in pieces (#1642). After a build with tapes most pages
// of a chapter are the pages of the document sent before: unchanged, or
// with their places in the source moved by the edit. The worker names
// those by their place in that document and sends the others; the client
// puts the document together from the one it holds.

import type { VDTDocument } from '../vdt.js';
import { SOURCE_KEYS, moveSourcePlaces, movesMadeOn, type Move } from '../pipeline/build/passMade.js';
import { renumberCopy } from '../pipeline/build/passRenumber.js';

/** The pages and blocks of the document last sent, as the worker holds
 *  them, and the number it was sent under. */
export interface SentDocument {
  seq: number;
  pages: readonly object[];
  blocks: readonly object[];
}

/** A document as it differs from the one sent under `base`. */
export interface DocumentPatch {
  base: number;
  /** Each page: its place in the document before, or the page. */
  pages: (number | object)[];
  /** Each block of the document's list, likewise. */
  blocks: (number | object)[];
  /** The moves made since on pages and blocks kept from the document
   *  before, in order, with the places (in that document) of what each
   *  list was made on. */
  moves: { list: Move[]; pages: number[]; blocks: number[] }[];
  /** The rest of the document: `pages` and `blocks` hold nothing. */
  rest: VDTDocument;
}

/** What is told the pages and blocks of `doc` have had done since they
 *  were last sent is forgotten: `doc` goes out whole. */
export function sentWhole(doc: VDTDocument, seq: number): SentDocument {
  for (const page of doc.pages) movesMadeOn(page);
  for (const block of doc.blocks) movesMadeOn(block);
  return { seq, pages: [...doc.pages], blocks: [...doc.blocks] };
}

/** `doc` as it differs from the document sent as `sent`. */
export function makeDocumentPatch(doc: VDTDocument, sent: SentDocument): DocumentPatch {
  const pageAt = new Map<object, number>(sent.pages.map((page, i) => [page, i]));
  const blockAt = new Map<object, number>(sent.blocks.map((block, i) => [block, i]));
  // The moves, by list: the pages and blocks a pass took share theirs.
  const moves = new Map<string, DocumentPatch['moves'][number]>();
  const note = (object: object, kind: 'pages' | 'blocks', at: number): void => {
    const made = movesMadeOn(object);
    if (!made || made.length === 0) return;
    const key = made.map((m) => (m.blocks ? `b${m.blocks.cut}:${m.blocks.tail}:${m.blocks.shift}:${m.blocks.idCut}:${m.blocks.idTail}:${m.blocks.idShift}` : `${m.at}:${m.delta}`)).join(',');
    let entry = moves.get(key);
    if (!entry) moves.set(key, (entry = { list: made, pages: [], blocks: [] }));
    entry[kind].push(at);
  };
  const pages = doc.pages.map((page) => {
    const at = pageAt.get(page);
    if (at === undefined) {
      movesMadeOn(page);
      return page;
    }
    note(page, 'pages', at);
    return at;
  });
  const blocks = doc.blocks.map((block) => {
    const at = blockAt.get(block);
    if (at === undefined) {
      movesMadeOn(block);
      return block;
    }
    note(block, 'blocks', at);
    return at;
  });
  return { base: sent.seq, pages, blocks, moves: [...moves.values()], rest: { ...doc, pages: [], blocks: [] } };
}

/** The places in the source at or after `at` are `delta` further on: how
 *  the text of one build differs from the text of the build before. */
export interface TextChange { at: number; delta: number }

/** How `after` differs from `before`, as one change: what lies after
 *  their common start and before their common end. Nothing when they are
 *  the same text. */
export function textChange(before: string, after: string): TextChange | undefined {
  if (before === after) return undefined;
  const most = Math.min(before.length, after.length);
  let head = 0;
  while (head < most && before.charCodeAt(head) === after.charCodeAt(head)) head++;
  let tail = 0;
  while (tail < most - head && before.charCodeAt(before.length - 1 - tail) === after.charCodeAt(after.length - 1 - tail)) tail++;
  return { at: before.length - tail, delta: after.length - before.length };
}

/** Whether `now` is `was` with its places in the source moved by
 *  `change`: every other member the same. `pairs` takes each block of
 *  `was` (a key of `blockAt`) met on the way, with the one that stands for
 *  it in `now`; `moved.any` is set when a place did move. */
function sameMoved(was: unknown, now: unknown, change: TextChange, places: boolean, blockAt: ReadonlyMap<object, number>, pairs: [object, number][], moved: { any: boolean }): boolean {
  if (typeof was === 'number') {
    if (!places || was < change.at) return was === now;
    if (change.delta !== 0) moved.any = true;
    return was + change.delta === now;
  }
  if (was === now) return true;
  if (typeof was !== 'object' || typeof now !== 'object' || was === null || now === null) return false;
  if (Array.isArray(was)) {
    if (!Array.isArray(now) || was.length !== now.length) return false;
    for (let i = 0; i < was.length; i++) if (!sameMoved(was[i], now[i], change, places, blockAt, pairs, moved)) return false;
    return true;
  }
  if (Array.isArray(now)) return false;
  const a = was as Record<string, unknown>;
  const b = now as Record<string, unknown>;
  let members = 0;
  for (const key in a) {
    members++;
    if (!(key in b) || !sameMoved(a[key], b[key], change, places || SOURCE_KEYS.has(key), blockAt, pairs, moved)) return false;
  }
  for (const key in b) if (key in b) members--;
  if (members !== 0) return false;
  const at = blockAt.get(was);
  if (at !== undefined) pairs.push([now, at]);
  return true;
}

/**
 * `doc`, laid out whole (a short chapter, whose tapes rest: every page is
 * a new object), as it differs from the document sent as `sent` (#1792):
 * a page that came out as the page before it at the same place, apart
 * from its places in the source, which `change` moved, is named by that
 * place, as a page the tapes kept is. `change`: how the text differs from
 * the text `sent` was laid out from.
 */
export function makeRestedPatch(doc: VDTDocument, sent: SentDocument, change: TextChange | undefined): DocumentPatch {
  const none: TextChange = change ?? { at: Infinity, delta: 0 };
  const blockAt = new Map<object, number>(sent.blocks.map((block, i) => [block, i]));
  const keptBlock = new Map<object, number>();
  const move: DocumentPatch['moves'][number] = { list: [{ at: none.at, delta: none.delta }], pages: [], blocks: [] };
  const pages = doc.pages.map((page, i) => {
    const before = sent.pages[i];
    const pairs: [object, number][] = [];
    const moved = { any: false };
    if (before === undefined || !sameMoved(before, page, none, false, blockAt, pairs, moved)) return page;
    for (const [block, at] of pairs) keptBlock.set(block, at);
    if (moved.any) {
      move.pages.push(i);
      for (const [, at] of pairs) move.blocks.push(at);
    }
    return i;
  });
  const blocks = doc.blocks.map((block) => keptBlock.get(block) ?? block);
  return { base: sent.seq, pages, blocks, moves: move.pages.length > 0 ? [move] : [], rest: { ...doc, pages: [], blocks: [] } };
}

/**
 * `doc` as it differs from the document sent as `sent`, however its build
 * went. `rested`: laid out whole, without tapes. A build with tapes whose
 * passes all started from their first block (an edit that made a block or
 * took one, as Enter and the key that joins two paragraphs do) kept no
 * page of the build before either, and its pages are told from those sent
 * by what they hold, as a rested build's are (#1803): the pages before
 * the edit stay the client's.
 */
export function makePatch(doc: VDTDocument, sent: SentDocument, rested: boolean, change: () => TextChange | undefined): DocumentPatch {
  if (rested) return makeRestedPatch(doc, sent, change());
  const patch = makeDocumentPatch(doc, sent);
  const kept = (list: readonly (number | object)[]): boolean => list.some((item) => typeof item === 'number');
  return kept(patch.pages) || kept(patch.blocks) ? patch : makeRestedPatch(doc, sent, change());
}

/**
 * The document `patch` describes, from `base`, the document it differs
 * from as the client holds it. `base` is used up: its unchanged pages are
 * the new document's, and the moved ones are moved in place.
 */
export function applyDocumentPatch(patch: DocumentPatch, base: VDTDocument): VDTDocument {
  for (const { list, pages, blocks } of patch.moves) {
    for (const { at, delta, blocks: renumber } of list) {
      const seen = new Set<object>();
      // An edit that made a block or took one (#1824): the blocks after it
      // have other numbers, on the pages kept from before as well.
      if (renumber) {
        for (const i of pages) renumberCopy(base.pages[i], renumber, seen);
        for (const i of blocks) renumberCopy(base.blocks[i], renumber, seen);
        continue;
      }
      for (const i of pages) moveSourcePlaces(base.pages[i], at, delta, seen);
      for (const i of blocks) moveSourcePlaces(base.blocks[i], at, delta, seen);
    }
  }
  const doc = patch.rest;
  doc.pages = patch.pages.map((page) => (typeof page === 'number' ? base.pages[page]! : page as VDTDocument['pages'][number]));
  doc.blocks = patch.blocks.map((block) => (typeof block === 'number' ? base.blocks[block]! : block as VDTDocument['blocks'][number]));
  return doc;
}
