import { resolvePagePaper } from '../defaults/output/folio.js';
import type { FolioPaperConfig } from '../types/output/folio.js';

/** Consecutive pages printed on one paper. */
export interface PageRun {
  pages: number;
  grammage: number;
  bulk: number;
}

/** The pages of a laid-out book grouped into runs of one paper: each page
 *  on its `:::paper` stock (`page.paper`) over the book's own (`paper`,
 *  usually `config.folio.paper`), by the same rule as Folio
 *  (`resolvePagePaper`). */
export function pageRunsOf(pages: readonly { paper?: FolioPaperConfig }[], paper?: FolioPaperConfig): PageRun[] {
  const runs: PageRun[] = [];
  for (const page of pages) {
    const p = resolvePagePaper(paper, page.paper);
    const last = runs[runs.length - 1];
    if (last && last.grammage === p.grammage && last.bulk === p.bulk) last.pages++;
    else runs.push({ pages: 1, grammage: p.grammage, bulk: p.bulk });
  }
  return runs;
}

/** The page count rounded up to whole signatures, and the blank pages that
 *  adds. Without a signature, the count rounded up to an even number. */
export function signaturePages(pages: number, signature?: number): { pages: number; blanks: number } {
  const unit = signature && signature > 0 ? signature : 2;
  const rounded = Math.ceil(pages / unit) * unit;
  return { pages: rounded, blanks: rounded - pages };
}

/** Thickness of one leaf (two pages), mm: grammage × bulk is its caliper
 *  in µm. */
export const leafMm = (grammage: number, bulk: number): number => (grammage * bulk) / 1000;

/** Where the spine a version's sheets use comes from, in the order it is
 *  decided:
 *  - `'override'`: the version's `spineOverride`, a figure set by hand
 *    (usually read off the printer's template);
 *  - `'estimate'`: a profile marked `spineEstimated`, whose calculated
 *    spine stands in for the one the platform's template gives;
 *  - `'pageCaliper'`: pages × the printer's thickness per page;
 *  - `'spineTable'`: the printer's table of finished spines by page count;
 *  - `'paper'`: the book's own paper, leaf by leaf (`spineFromRuns`). */
export type SpineSource = 'override' | 'estimate' | 'pageCaliper' | 'spineTable' | 'paper';

export interface SpineReading {
  /** Pages after rounding to the signature, and the blanks that added. */
  pages: number;
  blanks: number;
  /** Thickness of the text block, mm. */
  block: number;
  /** Spine of the block: block + the binding's allowance, mm. */
  spine: number;
}

/** The spine of a book from its runs of paper: each leaf (two pages) at
 *  the caliper of the paper its first page is printed on, so a leaf that
 *  straddles two runs is counted once; the blanks of the last signature on
 *  the last run's paper; plus `allowance` (glue, sewing, cover board). */
export function spineFromRuns(runs: readonly PageRun[], signature: number | undefined, allowance: number): SpineReading {
  const count = runs.reduce((n, r) => n + r.pages, 0);
  const { pages, blanks } = signaturePages(count, signature);
  let block = 0;
  // `start` is the book page each run begins on; a leaf begins on an even
  // page (0-based), and belongs to the run holding that page.
  let start = 0;
  runs.forEach((run, i) => {
    const end = start + run.pages + (i === runs.length - 1 ? blanks : 0);
    const firstLeaf = Math.ceil(start / 2);
    const leaves = Math.ceil(end / 2) - firstLeaf;
    block += leaves * leafMm(run.grammage, run.bulk);
    start = end;
  });
  return { pages, blanks, block, spine: block + allowance };
}

/** The spine of a book printed on a platform's paper of a known
 *  thickness per page (`caliper`, mm): pages × caliper, plus `allowance`.
 *  The book's own paper runs only give the page count. */
export function spineFromCaliper(count: number, signature: number | undefined, caliper: number, allowance: number): SpineReading {
  const { pages, blanks } = signaturePages(count, signature);
  const block = pages * caliper;
  return { pages, blanks, block, spine: block + allowance };
}

/** The finished spine a step table gives for `pages`, mm: the first step
 *  that holds the count, the last for any count beyond. */
export function spineFromTable(table: readonly { upToPages: number; mm: number }[], pages: number): number {
  const step = table.find((s) => pages <= s.upToPages) ?? table[table.length - 1];
  return step?.mm ?? 0;
}
