// The tapes of a document (#1639): what its host keeps from one build to
// the next (`BuildDocumentOptions.tapes`), and what the last build did with
// them. What a pass records and how it starts from the pass before is in
// `passReuse.ts`.

import type { TapeImage } from './passTape.js';
import type { WaitingMoves } from './passMade.js';
import { undoRenumbering, type Renumbered } from './passRenumber.js';
import type { Names, PassSetup } from './passSetups.js';

export interface Checkpoint {
  /** The block the pass was about to place. */
  blockIdx: number;
  /** The highest block it had read. */
  readUpTo: number;
  /** How many reads of the hints it had made (`PassTape.hintReads`). */
  hintReads: number;
  image: TapeImage;
  /** Taken from the pass before past the block where this pass rejoined
   *  it (#1650). Its closed pages are that pass's, their places in the
   *  source not moved by the edits since: a pass that rejoins at it pairs
   *  them, one that starts from it keeps or takes what the build before
   *  made of them, their places moved (#1660). */
  carried?: true;
  /** Carried through an edit that changed the number of blocks (#1824):
   *  its closed pages name the blocks after that edit by the numbers they
   *  had. A pass may rejoin at it (closed pages are not read then), none
   *  starts from it. */
  renumbered?: true;
}

/** What a pass leaves for the same pass of the next build. */
export interface PassRecord extends PassSetup {
  /** The content blocks, for where each stands in the source. */
  blocks: readonly { sourceStart: number; sourceEnd: number }[];
  /** The text the blocks were read from. */
  body: string;
  /** Fonts and engines the pass measured with. */
  environment: string;
  /** Whether an object is on the pass's tape (state, not setup). */
  tracks: (value: object) => boolean;
  names: Names;
  checkpoints: Checkpoint[];
  /** The reads of the hints the pass made, in order. */
  hintReads: [member: string, key: unknown][];
  /** The number the next block made was to take (`PassState.blockIdCounter`)
   *  when the pass came to each content block (#1824); a block set inside
   *  another's turn has none. */
  idAt: (number | undefined)[];
  /** The pass's pages and blocks as it placed them and as its finish (and
   *  the marks after it) left them, place by place; its document, whose
   *  block list ends with what the finish added. */
  finished?: { placed: Listed; made: Listed; doc: Listed; lastPlace: (number | undefined)[]; moves?: WaitingMoves; movesFrom?: number };
  /** The tape once the pass had placed its last block. */
  end?: TapeImage;
  /** Freeze pages or blocks of this pass (its own setup left alone). */
  freeze: (values: readonly unknown[]) => void;
}

export interface Listed {
  pages: object[];
  blocks: object[];
}

/** What the last build with a set of tapes did, for tests and benchmarks. */
export interface LayoutTapeStats {
  /** Placement passes run. */
  passes: number;
  /** The block each pass started from (0: from the first). */
  startedAt: number[];
  /** Why a pass that had a pass before it started from its first block. */
  reasons: string[];
  /** Passes placed again from the first block after starting from a
   *  checkpoint (a write to a closed page). */
  placedAgain: number;
  /** For each pass, the pages that kept what the build before made of
   *  them: not finished again. */
  pagesKept: number[];
  /** For each pass, the block where it rejoined the pass before it and
   *  stopped placing (undefined: it placed to its last block), and the
   *  pages after that block it took from the build before. */
  rejoinedAt: (number | undefined)[];
  pagesTaken: number[];
  /** For a pass that tried to rejoin and did not: the last block it tried
   *  at and what first differed there. */
  apartAt: (string | undefined)[];
  /** The build was done again without what the build before left: a
   *  step after the placing wrote to a page that was kept. */
  builtAgain: boolean;
  /** Where that write was, when there was one. */
  builtAgainAt?: string;
}

/**
 * The checkpoints of a document's layout, kept by its host from one build
 * to the next (`BuildDocumentOptions.tapes`): a build of the document
 * after an edit then places only from the page before the edit. One set
 * of tapes serves one document (a chapter); its content, configuration
 * and resources must not be changed in place between two builds.
 */
export interface LayoutTapes {
  readonly stats: LayoutTapeStats;
}

/** How a host's tapes behave (`createLayoutTapes`). */
export interface LayoutTapesOptions {
  /** A document laid out on fewer pages than this is laid out without the
   *  tapes, until it has as many again (#1650): on a short chapter what a
   *  pass records costs more than what the next build saves. 0 (the
   *  default): the tapes always record. */
  restBelowPages?: number;
}

const noStats = (): LayoutTapeStats => ({ passes: 0, startedAt: [], reasons: [], placedAgain: 0, pagesKept: [], rejoinedAt: [], pagesTaken: [], apartAt: [], builtAgain: false });

export class Tapes implements LayoutTapes {
  constructor(readonly restBelowPages = 0) {}
  /** The last build was of fewer pages than {@link restBelowPages}. */
  resting = false;
  previous: (PassRecord | undefined)[] = [];
  current: (PassRecord | undefined)[] = [];
  private held: (PassRecord | undefined)[] | undefined;
  stats: LayoutTapeStats = noStats();
  /** The build is done again because a page it kept never had its marks:
   *  a pass of the build before whose pages never had them is not used. */
  marksOnly = false;
  /** The pages of the build before this build gave other block numbers
   *  (#1824): given back the numbers they had if the build does not end. */
  renumbered: Renumbered[] = [];

  /** A build starts: its passes pair with those of the build before. */
  begin(): void {
    this.marksOnly = false;
    this.held = this.previous;
    this.previous = this.current;
    this.current = [];
    this.renumbered = [];
    this.stats = noStats();
  }

  /** The build did not end (cancelled, failed): the build before stands. */
  abandon(): void {
    const stands = this.takeBack();
    this.current = stands ? this.previous : [];
    this.previous = stands ? this.held ?? [] : [];
    if (!stands) this.held = undefined;
  }

  /** Give the pages of the build before the numbers they had (#1824).
   *  False when they could not be: no build starts from them again. */
  private takeBack(): boolean {
    const stands = undoRenumbering(this.renumbered);
    this.renumbered = [];
    return stands;
  }

  /** The build is done again from the build before, without the passes
   *  of that build whose pages never had their marks. */
  retry(error: Error): void {
    if (!this.takeBack()) return this.forget(error);
    this.current = [];
    this.marksOnly = true;
    this.stats = { ...noStats(), builtAgain: true, builtAgainAt: whereOf(error) };
  }

  /** Forget every build: the next one starts from nothing. */
  forget(error: Error): void {
    this.previous = [];
    this.current = [];
    this.held = undefined;
    this.renumbered = [];
    this.stats = { ...noStats(), builtAgain: true, builtAgainAt: whereOf(error) };
  }
}

/** Where `error` was thrown, in a line. */
const whereOf = (error: Error): string => String(error.stack).split('\n').slice(0, 4).map((line) => line.trim().replace(/\(.*\/(src|dist)\//, '(')).join(' < ');

/** Tapes for one document. */
export function createLayoutTapes(options?: LayoutTapesOptions): LayoutTapes {
  return new Tapes(options?.restBelowPages);
}

/** Whether the next build with `tapes` is to be laid out without them. */
export function tapesRest(tapes: LayoutTapes): boolean {
  return (tapes as Tapes).resting;
}

/** A build with `tapes` (resting or not) laid its document out on
 *  `pages` pages. Tapes that start or stop resting forget every build: the
 *  next one that records starts from nothing. */
export function noteTapedPages(tapes: LayoutTapes, pages: number): void {
  const t = tapes as Tapes;
  const resting = pages < t.restBelowPages;
  if (resting === t.resting) return;
  t.resting = resting;
  t.previous = [];
  t.current = [];
}

/** A build with `tapes` starts. */
export function beginLayoutTapes(tapes: LayoutTapes | undefined): void {
  (tapes as Tapes | undefined)?.begin();
}

/** A build with `tapes` did not end. */
export function abandonLayoutTapes(tapes: LayoutTapes | undefined): void {
  (tapes as Tapes | undefined)?.abandon();
}

/** A build with `tapes` wrote to a page it had kept from the build before
 *  and is done again: with the same tapes, emptied. */
export function forgetLayoutTapes(tapes: LayoutTapes, error: Error): void {
  (tapes as Tapes).forget(error);
}

/** A build with `tapes` kept a page that never had its marks and is done
 *  again from the build before, without its passes whose pages lack them. */
export function retryLayoutTapes(tapes: LayoutTapes, error: Error): void {
  (tapes as Tapes).retry(error);
}

/** The place of the next pass among the passes of the build. */
export function nextTapePass(tapes: LayoutTapes | undefined): number | undefined {
  return tapes ? (tapes as Tapes).stats.passes++ : undefined;
}

/** Pass `ordinal` started from a checkpoint and could not go on: it leaves
 *  no record, and is placed again without the tapes. */
export function dropTapePass(tapes: LayoutTapes, ordinal: number): void {
  const t = tapes as Tapes;
  t.current[ordinal] = undefined;
  t.stats.startedAt[ordinal] = 0;
  t.stats.placedAgain++;
}
