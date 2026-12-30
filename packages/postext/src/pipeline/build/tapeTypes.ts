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
