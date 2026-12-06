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

/**
 * `doc` as it differs from the document sent as `sent`.
 *
 * With `change` (how the text differs from the text `sent` was laid out
 * from), a page the tapes did not keep is compared with the page sent
 * before at its place, and named by that place when it holds the same but
 * for its places in the source, as a page of a build whose tapes rest is
 * (#1824). A pass places again the pages between its checkpoint and the
 * edit, and all of them when it starts from its first block: they come out
 * as they were, in other objects. On the showcase books that is 52 to 91 %
 * of the pages the tapes do not keep.
 */
export function makeDocumentPatch(doc: VDTDocument, sent: SentDocument, change?: () => TextChange | undefined): DocumentPatch {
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
  /** The pages and blocks of `sent` the tapes kept: none is named twice. */
  const pagesKept = new Set<number>();
  const blocksKept = new Set<number>();
  const pages: (number | object)[] = doc.pages.map((page) => {
    const at = pageAt.get(page);
    if (at === undefined) {
      movesMadeOn(page);
      return page;
    }
    note(page, 'pages', at);
    pagesKept.add(at);
    return at;
  });
  for (const block of doc.blocks) {
    const at = blockAt.get(block);
    if (at !== undefined) blocksKept.add(at);
  }
  // The pages placed again that hold what the page before held.
  const alike = new Map<object, number>();
  const edit = change && pages.some((page, i) => typeof page !== 'number' && !pagesKept.has(i) && i < sent.pages.length) ? change() ?? NO_CHANGE : undefined;
  const move: DocumentPatch['moves'][number] | undefined = edit ? { list: [{ at: edit.at, delta: edit.delta }], pages: [], blocks: [] } : undefined;
  if (edit && move) {
    for (let i = 0; i < pages.length; i++) {
      const before = sent.pages[i];
      if (typeof pages[i] === 'number' || before === undefined || pagesKept.has(i)) continue;
      const pairs: [object, number][] = [];
      const moved = { any: false };
      if (!sameMoved(before, pages[i], edit, false, blockAt, pairs, moved, true) || pairs.some(([, at]) => blocksKept.has(at))) continue;
      pages[i] = i;
      for (const [block, at] of pairs) alike.set(block, at);
      if (moved.any) {
        move.pages.push(i);
        for (const [, at] of pairs) move.blocks.push(at);
      }
    }
  }
  const blocks = doc.blocks.map((block) => {
    const at = blockAt.get(block);
    if (at === undefined) {
      movesMadeOn(block);
      return alike.get(block) ?? block;
    }
    note(block, 'blocks', at);
    return at;
  });
  return { base: sent.seq, pages, blocks, moves: move && move.pages.length > 0 ? [...moves.values(), move] : [...moves.values()], rest: { ...doc, pages: [], blocks: [] } };
}

const NO_CHANGE: TextChange = { at: Infinity, delta: 0 };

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
 *  it in `now`; `moved.any` is set when a place did move. `apart`: a block
 *  of `blockAt` that is the same object in both is no match (a build with
 *  tapes moves the places of the blocks it keeps where they are, and tells
 *  of each by itself: its page is sent). */
function sameMoved(was: unknown, now: unknown, change: TextChange, places: boolean, blockAt: ReadonlyMap<object, number>, pairs: [object, number][], moved: { any: boolean }, apart = false): boolean {
  if (typeof was === 'number') {
    if (!places || was < change.at) return was === now;
    if (change.delta !== 0) moved.any = true;
    return was + change.delta === now;
  }
  if (was === now) return !(apart && typeof was === 'object' && was !== null && blockAt.has(was));
  if (typeof was !== 'object' || typeof now !== 'object' || was === null || now === null) return false;
  if (Array.isArray(was)) {
    if (!Array.isArray(now) || was.length !== now.length) return false;
    for (let i = 0; i < was.length; i++) if (!sameMoved(was[i], now[i], change, places, blockAt, pairs, moved, apart)) return false;
    return true;
  }
  if (Array.isArray(now)) return false;
  const a = was as Record<string, unknown>;
  const b = now as Record<string, unknown>;
  let members = 0;
  for (const key in a) {
    members++;
    if (!(key in b) || !sameMoved(a[key], b[key], change, places || SOURCE_KEYS.has(key), blockAt, pairs, moved, apart)) return false;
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
 * went. `rested`: laid out whole, without tapes. A build with tapes names
 * the pages it kept, and the ones it placed again are told from those sent
 * by what they hold, as a rested build's are: all of them when every pass
 * started from its first block (#1803: the pages before an Enter stay the
 * client's), and those between a pass's checkpoint and the edit (#1824).
 */
export function makePatch(doc: VDTDocument, sent: SentDocument, rested: boolean, change: () => TextChange | undefined): DocumentPatch {
  return rested ? makeRestedPatch(doc, sent, change()) : makeDocumentPatch(doc, sent, change);
}

/**
 * The document `patch` describes, from `base`, the document it differs
 * from as the client holds it. `base` is used up: its unchanged pages are
 * the new document's, and the moved ones are moved in place.
 */
export function applyDocumentPatch(patch: DocumentPatch, base: VDTDocument): VDTDocument {
  // What two pages of `base` share (the places of a paragraph that runs
  // from one page to the next are one list) is moved once by a change of
  // the text, though one page be named by the tapes and the other by what
  // it holds, each in its own entry of `moves`: the entries tell of the
  // same change, the n-th of each with the n-th of the others. They may
  // put it at another place of the text (where it begins, where it ends),
  // which is the same for anything the edit did not reach, and nothing it
  // reached is kept.
  const movedBy = new Map<string, Set<object>>();
  for (const { list, pages, blocks } of patch.moves) {
    let nth = 0;
    for (const { at, delta, blocks: renumber } of list) {
      // An edit that made a block or took one (#1824): the blocks after it
      // have other numbers, on the pages kept from before as well.
      if (renumber) {
        const seen = new Set<object>();
        for (const i of pages) renumberCopy(base.pages[i], renumber, seen);
        for (const i of blocks) renumberCopy(base.blocks[i], renumber, seen);
        continue;
      }
      const key = `${nth++}:${delta}`;
      let seen = movedBy.get(key);
      if (!seen) movedBy.set(key, (seen = new Set<object>()));
      for (const i of pages) moveSourcePlaces(base.pages[i], at, delta, seen);
      for (const i of blocks) moveSourcePlaces(base.blocks[i], at, delta, seen);
    }
  }
  const doc = patch.rest;
  doc.pages = patch.pages.map((page) => (typeof page === 'number' ? base.pages[page]! : page as VDTDocument['pages'][number]));
  doc.blocks = patch.blocks.map((block) => (typeof block === 'number' ? base.blocks[block]! : block as VDTDocument['blocks'][number]));
  return doc;
}
