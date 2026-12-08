// Enter and the key that joins two paragraphs, when their column cannot
// take them (#1843): the chapter built whole on this thread, as the worker
// will build it, when that build fits the time a host gives it.
//
// The time is not guessed from the pages. Each whole build here is timed,
// and the next is made only when the time per page of the last builds,
// their median (the slowest while fewer than three are timed), times the
// pages of the chapter, fits `budget`: builds of one chapter on one
// machine range over four times, and neither one quick build nor one slow
// one decides. The first measures are taken while the host is idle
// (`ready`): a build that fills the measurements, then one timed at each
// idle moment until three are, and more while the estimate overruns the
// budget by less than twice, five in a row at most (the first builds of a
// page are its slowest). A chapter that overruns it by more is measured no
// further.
//
// Nor is a build made that would set the text otherwise than the worker
// (#1846). A build timed while idle is of the text the document shown was
// laid out from, and must paint as it does: where it does not (a face the
// page has not loaded, measured otherwise than the worker's), no whole
// build is made until one timed later does. The worker starts the maths
// engine and the music engraver before a build that needs them; on the
// page's thread they run only if the host started them. A build that set a
// formula as a placeholder box, or a text that holds a score, is built
// whole only once the engine runs here: it is started then, at an idle
// moment.

import { buildDocument } from '../pipeline/index.js';
import { formulasUnset, initMathEngine, isMathReady } from '../math/engine.js';
import { contentHasScore, initMusicEngine, isMusicReady } from '../music/index.js';
import { BODY_SOURCE_KEYS, SOURCE_KEYS } from '../pipeline/build/passMade.js';
import type { PostextConfig, PostextContent } from '../types.js';
import type { VDTDocument, VDTPage } from '../vdt.js';
import type { MeasurementCache } from '../measure/index.js';
import type { LayoutAheadPaint, LayoutAheadRefusal, SourceEdit } from './types.js';
import { pagesAreas } from './moves.js';

/** `LayoutAheadOptions.budget` by default, in milliseconds: a build and
 *  the painting of its pages within the frame of the key (16.7 ms). */
export const BUDGET = 14;

/** The builds the estimate reads. */
const KEPT = 5;
/** The builds timed while idle before the keys' builds take over. */
const FIRST = 3;

/** Milliseconds between the idle builds that look again whether this
 *  thread lays the text out as the worker did, while it did not. */
const RECHECK = 2000;

/** Less than any page takes to build: a chapter whose pages at this
 *  rate already overrun the budget is not built to be measured. */
const FLOOR = 0.5;

/** A whole build here is only painted: its warnings come with the
 *  worker's build of the same text (#1847). */
const PAINTED = { warnings: false } as const;

const now: () => number = typeof performance !== 'undefined' ? () => performance.now() : () => Date.now();

/** What a document holds beside its pages that no painter reads. */
const UNPAINTED: ReadonlySet<string> = new Set([
  'pages', 'blocks', 'warnings', 'contentWarnings', 'configWarnings', 'indexMarks', 'anchors', 'metadataSources',
  'carriedOutline', 'pendingJumps', 'exercises', 'exerciseDigital', 'converged', 'iterationCount',
]);

/** Numbers closer than this paint the same: a line Enter shifted in its
 *  column lands within float noise of where a build puts it (#1853). */
const NEAR = 1e-6;

/** The objects of one document met beside each of the other's: the first
 *  one met, and any more. One object may stand beside several equal ones:
 *  a segment two table cells share in one build may be two in another
 *  (#1853). */
interface Pairs { first: Map<object, object>; more: Map<object, Set<object>> }

const pairsOf = (): Pairs => ({ first: new Map(), more: new Map() });

/** Whether `a` was met beside `b`; it is noted if not. */
function met(a: object, b: object, pairs: Pairs): boolean {
  const first = pairs.first.get(a);
  if (first === undefined) {
    pairs.first.set(a, b);
    return false;
  }
  if (first === b) return true;
  const more = pairs.more.get(a);
  if (more === undefined) pairs.more.set(a, new Set([b]));
  else if (more.has(b)) return true;
  else more.add(b);
  return false;
}

/** Whether two values paint the same: equal but for places in the source
 *  (those in the body too, #1871), numbers within `NEAR`. An object of
 *  another kind than a plain one (a bitmap, a path) is the same only when
 *  it is the same object. */
function same(a: unknown, b: unknown, pairs: Pairs): boolean {
  if (a === b) return true;
  if (typeof a !== 'object' || typeof b !== 'object' || a === null || b === null) {
    return typeof a === 'number' && typeof b === 'number' && (Math.abs(a - b) <= NEAR || (Number.isNaN(a) && Number.isNaN(b)));
  }
  // A pair met before is taken as the same: had it differed, the
  // comparison would have ended there.
  if (met(a, b, pairs)) return true;
  if (Array.isArray(a)) {
    if (!Array.isArray(b) || a.length !== b.length) return false;
    for (let i = 0; i < a.length; i++) if (!same(a[i], b[i], pairs)) return false;
    return true;
  }
  if (Array.isArray(b)) return false;
  const proto = Object.getPrototypeOf(a) as unknown;
  if ((proto !== Object.prototype && proto !== null) || Object.getPrototypeOf(b) !== proto) return false;
  const x = a as Record<string, unknown>;
  const y = b as Record<string, unknown>;
  let count = 0;
  for (const key in x) {
    if (SOURCE_KEYS.has(key) || BODY_SOURCE_KEYS.has(key) || x[key] === undefined) continue;
    count++;
    if (!same(x[key], y[key], pairs)) return false;
  }
  for (const key in y) if (!SOURCE_KEYS.has(key) && !BODY_SOURCE_KEYS.has(key) && y[key] !== undefined) count--;
  return count === 0;
}

function pageSame(a: VDTPage, b: VDTPage): boolean {
  return a.width === b.width && a.height === b.height && a.index === b.index && same(a, b, pairsOf());
}

function restSame(a: VDTDocument, b: VDTDocument): boolean {
  const x = a as unknown as Record<string, unknown>;
  const y = b as unknown as Record<string, unknown>;
  const pairs = pairsOf();
  for (const key of new Set([...Object.keys(x), ...Object.keys(y)])) if (!UNPAINTED.has(key) && !same(x[key], y[key], pairs)) return false;
  return true;
}

/** The pages of `after` that do not paint as the pages of `before` at
 *  their place: every one when what the documents hold beside their pages
 *  differs. A page the viewer is then given in place of the one it shows
 *  paints the same, and the worker's layout of the same text, compared
 *  page by page, paints nothing again. Given the `edit` `after` was laid
 *  out from, the lines a page holds of the pages before are told as moves
 *  (#1848), and the rest of what changed on it as areas. */
export function pagesToPaint(before: VDTDocument, after: VDTDocument, edit?: SourceEdit): LayoutAheadPaint[] {
  const all = !restSame(before, after);
  const changed: number[] = [];
  after.pages.forEach((page, pageIndex) => {
    const was = before.pages[pageIndex];
    if (all || !was || !pageSame(was, page)) changed.push(pageIndex);
  });
  if (all || !edit) return changed.map((pageIndex) => ({ pageIndex, box: { x: 0, y: 0, width: after.pages[pageIndex]!.width, height: after.pages[pageIndex]!.height } }));
  return pagesAreas(before, after, changed, edit);
}

/** What `pages` pages take by `perPage`, the times per page of the last
 *  builds: their median, or the slowest while fewer than three. */
export function estimateOf(perPage: readonly number[], pages: number): number | undefined {
  if (perPage.length === 0) return undefined;
  const sorted = [...perPage].sort((a, b) => a - b);
  return sorted[sorted.length < FIRST ? sorted.length - 1 : Math.floor(sorted.length / 2)]! * pages;
}

export class WholeBuild {
  /** Milliseconds a page took in the last whole builds timed here. */
  private readonly perPage: number[] = [];
  /** Builds timed while idle since the last one made for a key. */
  private idle = 0;
  /** A build here set a formula as a placeholder box: none is made until
   *  the maths engine runs on this thread. */
  private math = false;
  /** Whether the last build timed while idle painted as the document it was
   *  timed beside (`ready`), that document, and when it was made. */
  private agrees: boolean | undefined;
  private checked: VDTDocument | undefined;
  private checkedAt = -Infinity;

  constructor(
    private readonly content: Omit<PostextContent, 'markdown'>,
    private readonly config: PostextConfig | undefined,
    private readonly cache: MeasurementCache,
    private readonly budget: number,
  ) {}

  /** Milliseconds a whole build of `pages` pages is taken to need. */
  private estimate(pages: number): number | undefined {
    return estimateOf(this.perPage, pages);
  }

  /** Whether a whole build of a document of `pages` pages, laid out from
   *  `markdown`, fits the budget and sets it as the worker will. */
  fits(pages: number, markdown: string): boolean {
    const ms = this.estimate(pages);
    return ms !== undefined && ms <= this.budget && this.agrees !== false && this.engines(markdown);
  }

  /** Whether the engines the worker would start for `markdown` run on this
   *  thread; one that does not is started. */
  private engines(markdown: string): boolean {
    if (this.math && !isMathReady()) return false;
    if (!isMusicReady() && contentHasScore({ markdown, ...(this.content.resources ? { resources: this.content.resources } : {}) })) {
      void initMusicEngine().catch(() => undefined);
      return false;
    }
    return true;
  }

  /** `markdown` built whole; a formula it set as a placeholder box starts
   *  the maths engine. */
  private build(markdown: string): VDTDocument {
    const unset = formulasUnset();
    const built = buildDocument({ ...this.content, markdown }, this.config, this.cache, PAINTED);
    if (formulasUnset() !== unset && !this.math) {
      this.math = true;
      void initMathEngine().catch(() => undefined);
    }
    return built;
  }

  private timed(markdown: string): VDTDocument {
    const t0 = now();
    const built = this.build(markdown);
    this.perPage.push((now() - t0) / Math.max(1, built.pages.length));
    if (this.perPage.length > KEPT) this.perPage.shift();
    return built;
  }

  /** While the host is idle, `document` laid out from `markdown`: time a
   *  whole build, while too few are timed to say what one takes, while
   *  the estimate overruns the budget by less than twice, or while the
   *  last did not paint as the document it was timed beside: again for
   *  each document shown, and every two seconds while one stays. A
   *  document the page laid out ahead that differs from a build says
   *  nothing of how this thread sets the text; the worker's next layout
   *  is checked as soon as it is shown (#1853). */
  ready(document: VDTDocument, markdown: string): void {
    const pages = document.pages.length;
    if (FLOOR * pages > this.budget) return;
    // An engine the text needs is started now, while idle.
    this.engines(markdown);
    const ms = this.estimate(pages);
    if (ms !== undefined) {
      const few = this.perPage.length < FIRST && this.idle < FIRST;
      const near = ms > this.budget && ms <= 2 * this.budget && this.idle < KEPT;
      const again = this.agrees === false && (document !== this.checked || now() - this.checkedAt >= RECHECK);
      if (!few && !near && !again) return;
    } else {
      // The first build fills the measurements; the ones timed are the
      // ones a key would make.
      this.build(markdown);
    }
    const built = this.timed(markdown);
    this.idle++;
    this.agrees = pagesToPaint(document, built).length === 0;
    this.checked = document;
    this.checkedAt = now();
  }

  /** `document`, laid out from `markdown`, after `edit`, built whole: or
   *  `budget` when that build would not fit. */
  layOut(document: VDTDocument, markdown: string, edit: SourceEdit): { document: VDTDocument; markdown: string; paint: LayoutAheadPaint[] } | LayoutAheadRefusal {
    const after = markdown.slice(0, edit.start) + edit.text + markdown.slice(edit.end);
    if (!this.fits(document.pages.length, after)) return 'budget';
    const built = this.timed(after);
    this.idle = 0;
    // The key put in the first formula: it waits for the engine.
    if (this.math && !isMathReady()) return 'budget';
    return { document: built, markdown: after, paint: pagesToPaint(document, built, edit) };
  }
}
