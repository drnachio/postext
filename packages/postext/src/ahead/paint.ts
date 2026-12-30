// Damage and timing shared by both checkout and packaged callers.
import { BODY_SOURCE_KEYS, SOURCE_KEYS } from '../pipeline/build/passMade.js';
import type { VDTDocument, VDTPage } from '../vdt.js';
import type { LayoutAheadPaint, SourceEdit } from './types.js';
import { pagesAreas } from './moves.js';

/** `LayoutAheadOptions.budget` by default, in milliseconds: a build and
 *  the painting of its pages within the frame of the key (16.7 ms). */
export const BUDGET = 14;

/** The builds the estimate reads. */
export const KEPT = 5;
/** The builds timed while idle before the keys' builds take over. */
export const FIRST = 3;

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
