// Enter and the key that joins two paragraphs, when their column cannot
// take them (#1843): the chapter built whole on this thread, as the worker
// will build it, when that build fits the time a host gives it.
//
// The time is not guessed from the pages. Each whole build here is timed,
// and the next is made only when the time per page it took, times the
// pages of the chapter, fits `budget`. The first measure is taken while
// the host is idle (`ready`): a build that fills the measurements, then
// one timed. A build made for a key that took longer than the budget (a
// collection of garbage, a slow frame) is measured again at the next idle
// moment, so that one slow build does not keep every key after it waiting
// for the worker.

import { buildDocument } from '../pipeline/index.js';
import { SOURCE_KEYS } from '../pipeline/build/passMade.js';
import type { PostextConfig, PostextContent } from '../types.js';
import type { VDTDocument, VDTPage } from '../vdt.js';
import type { MeasurementCache } from '../measure/index.js';
import type { LayoutAheadPaint, LayoutAheadRefusal, SourceEdit } from './types.js';

/** `LayoutAheadOptions.budget` by default, in milliseconds. */
export const BUDGET = 8;

/** Less than any page takes to build: a chapter whose pages at this
 *  rate already overrun the budget is not built to be measured. */
const FLOOR = 0.5;

const now: () => number = typeof performance !== 'undefined' ? () => performance.now() : () => Date.now();

/** What a document holds beside its pages that no painter reads. */
const UNPAINTED: ReadonlySet<string> = new Set([
  'pages', 'blocks', 'warnings', 'contentWarnings', 'configWarnings', 'indexMarks', 'anchors', 'metadataSources',
  'carriedOutline', 'pendingJumps', 'exercises', 'exerciseDigital', 'converged', 'iterationCount',
]);

/** Whether two values paint the same: equal but for places in the source.
 *  An object of another kind than a plain one (a bitmap, a path) is the
 *  same only when it is the same object. */
function same(a: unknown, b: unknown, pairs: Map<object, object>): boolean {
  if (a === b) return true;
  if (typeof a !== 'object' || typeof b !== 'object' || a === null || b === null) {
    return typeof a === 'number' && typeof b === 'number' && Number.isNaN(a) && Number.isNaN(b);
  }
  const paired = pairs.get(a);
  if (paired !== undefined) return paired === b;
  pairs.set(a, b);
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
    if (SOURCE_KEYS.has(key) || x[key] === undefined) continue;
    count++;
    if (!same(x[key], y[key], pairs)) return false;
  }
  for (const key in y) if (!SOURCE_KEYS.has(key) && y[key] !== undefined) count--;
  return count === 0;
}

function pageSame(a: VDTPage, b: VDTPage): boolean {
  return a.width === b.width && a.height === b.height && a.index === b.index && same(a, b, new Map());
}

function restSame(a: VDTDocument, b: VDTDocument): boolean {
  const x = a as unknown as Record<string, unknown>;
  const y = b as unknown as Record<string, unknown>;
  const pairs = new Map<object, object>();
  for (const key of new Set([...Object.keys(x), ...Object.keys(y)])) if (!UNPAINTED.has(key) && !same(x[key], y[key], pairs)) return false;
  return true;
}

/** The pages of `after` that do not paint as the pages of `before` at
 *  their place: every one when what the documents hold beside their pages
 *  differs. A page the viewer is then given in place of the one it shows
 *  paints the same, and the worker's layout of the same text, compared
 *  page by page, paints nothing again. */
export function pagesToPaint(before: VDTDocument, after: VDTDocument): LayoutAheadPaint[] {
  const all = !restSame(before, after);
  const paint: LayoutAheadPaint[] = [];
  after.pages.forEach((page, pageIndex) => {
    const was = before.pages[pageIndex];
    if (all || !was || !pageSame(was, page)) paint.push({ pageIndex, box: { x: 0, y: 0, width: page.width, height: page.height } });
  });
  return paint;
}

export class WholeBuild {
  /** Milliseconds a page took in the last whole build timed here. */
  private perPage: number | undefined;
  /** That build was made while the host was idle, not for a key. */
  private idle = false;

  constructor(
    private readonly content: Omit<PostextContent, 'markdown'>,
    private readonly config: PostextConfig | undefined,
    private readonly cache: MeasurementCache,
    private readonly budget: number,
  ) {}

  private fits(pages: number): boolean {
    return this.perPage !== undefined && this.perPage * pages <= this.budget;
  }

  private timed(markdown: string): VDTDocument {
    const t0 = now();
    const built = buildDocument({ ...this.content, markdown }, this.config, this.cache);
    this.perPage = (now() - t0) / Math.max(1, built.pages.length);
    return built;
  }

  /** While the host is idle, `document` laid out from `markdown`: measure
   *  what a whole build takes, when nothing measured says yet, or when the
   *  last build for a key overran the budget. */
  ready(document: VDTDocument, markdown: string): void {
    const pages = document.pages.length;
    if (FLOOR * pages > this.budget) return;
    if (this.perPage !== undefined && (this.idle || this.fits(pages))) return;
    // The first build fills the measurements; the one timed is the one a
    // key would make.
    if (this.perPage === undefined) buildDocument({ ...this.content, markdown }, this.config, this.cache);
    this.timed(markdown);
    this.idle = true;
  }

  /** `document`, laid out from `markdown`, after `edit`, built whole: or
   *  `budget` when that build would not fit. */
  layOut(document: VDTDocument, markdown: string, edit: SourceEdit): { document: VDTDocument; markdown: string; paint: LayoutAheadPaint[] } | LayoutAheadRefusal {
    if (!this.fits(document.pages.length)) return 'budget';
    const after = markdown.slice(0, edit.start) + edit.text + markdown.slice(edit.end);
    const built = this.timed(after);
    this.idle = false;
    return { document: built, markdown: after, paint: pagesToPaint(document, built) };
  }
}
