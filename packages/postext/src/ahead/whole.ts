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
// page are its slowest). A chapter that overruns it is timed again from
// time to time while idle (#1880), the more rarely the more it overruns,
// so that the first builds of a cold page do not decide for good; and
// while those builds come in under the budget, at each idle moment, five
// at most between two keys laid out ahead, until the estimate follows
// them.
//
// A build made while an engine the text needs had not started here, the
// maths engine or the music engraver, or the build that started it, is not
// timed: it set formulas as placeholder boxes, and the builds after it pay
// for the engine's start. The timings start over once the engine runs.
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
import { contentNeedsWordLists, loadContentWordLists, wordListGeneration } from '../measure/wordLists/index.js';
import type { PostextConfig, PostextContent } from '../types.js';
import type { VDTDocument } from '../vdt.js';
import type { MeasurementCache } from '../measure/index.js';
import type { LayoutAheadPaint, LayoutAheadRefusal, SourceEdit } from './types.js';
import { estimateOf, pagesToPaint, KEPT, FIRST } from './paint.js';
export { BUDGET, estimateOf, pagesToPaint } from './paint.js';

/** Milliseconds between the idle builds that look again whether this
 *  thread lays the text out as the worker did, while it did not. */
const RECHECK = 2000;

/** Milliseconds between the idle builds of a chapter that overran the
 *  budget, for each budget its estimate takes: a build that takes three
 *  budgets is made every second and a half, so these builds take one part
 *  in `LATER / budget` of the idle time at most. */
const LATER = 500;

/** Less than any page takes to build: a chapter whose pages at this
 *  rate already overrun the budget is not built to be measured. */
const FLOOR = 0.5;

/** A whole build here is only painted: its warnings come with the
 *  worker's build of the same text (#1847). */
const PAINTED = { warnings: false } as const;

const now: () => number = typeof performance !== 'undefined' ? () => performance.now() : () => Date.now();

/** The engines that run on this thread. */
const enginesNow = (): number => (isMathReady() ? 1 : 0) + (isMusicReady() ? 2 : 0) + wordListGeneration() * 4;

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
  /** Idle builds timed because the last one fit the budget though the
   *  estimate did not, since a key was last laid out ahead. */
  private warming = 0;
  /** The engines that ran here when the builds of `perPage` were timed. */
  private engines = enginesNow();

  constructor(
    private readonly content: Omit<PostextContent, 'markdown'>,
    private readonly config: PostextConfig | undefined,
    private readonly cache: MeasurementCache,
    private readonly budget: number,
    private readonly clock: () => number = now,
  ) {}

  /** Milliseconds a whole build of `pages` pages is taken to need. */
  private estimate(pages: number): number | undefined {
    return estimateOf(this.perPage, pages);
  }

  /** Whether a whole build of a document of `pages` pages, laid out from
   *  `markdown`, fits the budget and sets it as the worker will. */
  fits(pages: number, markdown: string): boolean {
    this.settle();
    const ms = this.estimate(pages);
    return ms !== undefined && ms <= this.budget && this.agrees !== false && this.started(markdown);
  }

  /** Whether the engines the worker would start for `markdown` run on this
   *  thread; one that does not is started. */
  private started(markdown: string): boolean {
    if (this.math && !isMathReady()) return false;
    if (!isMusicReady() && contentHasScore({ markdown, ...(this.content.resources ? { resources: this.content.resources } : {}) })) {
      void initMusicEngine().catch(() => undefined);
      return false;
    }
    // The word lists of Thai, Lao, Khmer and Myanmar (#2015), which the
    // worker loads before it builds.
    const content = { markdown, ...(this.content.resources ? { resources: this.content.resources } : {}) };
    if (contentNeedsWordLists(content)) {
      void loadContentWordLists(content).catch(() => undefined);
      return false;
    }
    return true;
  }

  /** The timings start over when an engine started here since they were
   *  taken: they were of builds that set its work as placeholders. */
  private settle(): void {
    const engines = enginesNow();
    if (engines === this.engines) return;
    this.engines = engines;
    this.perPage.length = 0;
    this.idle = 0;
    this.warming = 0;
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

  /** `markdown` built whole and timed, unless an engine it needs had not
   *  started here or the build started one. */
  private timed(markdown: string): VDTDocument {
    this.settle();
    const t0 = this.clock();
    const built = this.build(markdown);
    const ms = this.clock() - t0;
    if (!this.started(markdown)) return built;
    this.perPage.push(ms / Math.max(1, built.pages.length));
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
   *  is checked as soon as it is shown (#1853). A chapter whose estimate
   *  overruns the budget is timed again after `LATER` for each budget the
   *  estimate takes, and at each idle moment while the last build fit the
   *  budget, five times at most between two keys laid out ahead (#1880). Nothing is built while an
   *  engine the text needs is starting. */
  ready(document: VDTDocument, markdown: string): void {
    const pages = document.pages.length;
    if (FLOOR * pages > this.budget) return;
    // An engine the text needs is started now, while idle.
    if (!this.started(markdown)) return;
    this.settle();
    const ms = this.estimate(pages);
    if (ms !== undefined) {
      const over = ms > this.budget;
      const few = this.perPage.length < FIRST && this.idle < FIRST;
      const near = over && ms <= 2 * this.budget && this.idle < KEPT;
      const again = this.agrees === false && (document !== this.checked || this.clock() - this.checkedAt >= RECHECK);
      const later = over && this.clock() - this.checkedAt >= LATER * (ms / this.budget);
      const quick = over && this.warming < KEPT && this.perPage.at(-1)! * pages <= this.budget;
      if (!few && !near && !again && !later && !quick) return;
      if (!few && !near && !again && !later) this.warming++;
    } else {
      // The first build fills the measurements; the ones timed are the
      // ones a key would make. One that set a formula as a placeholder box
      // started the maths engine: the timing waits for it.
      this.build(markdown);
      if (!this.started(markdown)) return;
    }
    const built = this.timed(markdown);
    this.idle++;
    this.agrees = pagesToPaint(document, built).length === 0;
    this.checked = document;
    this.checkedAt = this.clock();
  }

  /** `document`, laid out from `markdown`, after `edit`, built whole: or
   *  `budget` when that build would not fit. */
  layOut(document: VDTDocument, markdown: string, edit: SourceEdit): { document: VDTDocument; markdown: string; paint: LayoutAheadPaint[] } | LayoutAheadRefusal {
    const after = markdown.slice(0, edit.start) + edit.text + markdown.slice(edit.end);
    if (!this.fits(document.pages.length, after)) return 'budget';
    const built = this.timed(after);
    this.idle = 0;
    this.warming = 0;
    // The key put in the first formula: it waits for the engine.
    if (this.math && !isMathReady()) return 'budget';
    return { document: built, markdown: after, paint: pagesToPaint(document, built, edit) };
  }
}
