/**
 * Whether two pages paint the same (#1789), for a host that hands the
 * viewer whole new documents: every page is then a new object, and most
 * of them hold what the page before held. Pure, tested without a browser.
 *
 * Two pages are alike when everything they hold is equal apart from their
 * places in the source: an edit moves those on every page after it, and
 * no painter reads them.
 */
import type { VDTDocument, VDTPage } from 'postext';

/** The members that hold places in the source (the engine's own list;
 *  one it gains later is compared like any other member, so the page is
 *  painted again: slower, never wrong). */
const SOURCE_KEYS: ReadonlySet<string> = new Set(['sourceStart', 'sourceEnd', 'sourceMap', 'attrSources', 'titleSourceStart', 'titleSourceEnd']);

/** What a document holds beside its pages that no painter reads: lists of
 *  places and reports of the build. */
const UNPAINTED: ReadonlySet<string> = new Set([
  'pages', 'blocks', 'warnings', 'contentWarnings', 'configWarnings', 'indexMarks', 'anchors', 'metadataSources',
  'carriedOutline', 'pendingJumps', 'exercises', 'exerciseDigital', 'converged', 'iterationCount',
]);

function alike(a: unknown, b: unknown, pairs: Map<object, object>): boolean {
  if (a === b) return true;
  if (typeof a !== 'object' || typeof b !== 'object' || a === null || b === null) {
    return typeof a === 'number' && typeof b === 'number' && Number.isNaN(a) && Number.isNaN(b);
  }
  // Objects shared inside a page (a paragraph's lines under two columns)
  // are compared once; a cycle ends here too.
  const paired = pairs.get(a);
  if (paired !== undefined) return paired === b;
  pairs.set(a, b);
  if (Array.isArray(a)) {
    if (!Array.isArray(b) || a.length !== b.length) return false;
    for (let i = 0; i < a.length; i++) if (!alike(a[i], b[i], pairs)) return false;
    return true;
  }
  if (Array.isArray(b)) return false;
  const proto = Object.getPrototypeOf(a) as unknown;
  // A bitmap, a typed array, a path: the same object or another page.
  if ((proto !== Object.prototype && proto !== null) || Object.getPrototypeOf(b) !== proto) return false;
  const x = a as Record<string, unknown>;
  const y = b as Record<string, unknown>;
  let count = 0;
  for (const key in x) {
    if (SOURCE_KEYS.has(key)) continue;
    const value = x[key];
    if (value === undefined) continue;
    count++;
    if (!alike(value, y[key], pairs)) return false;
  }
  for (const key in y) if (!SOURCE_KEYS.has(key) && y[key] !== undefined) count--;
  return count === 0;
}

/** Whether two plain values (a mark's shapes, a selection's pieces) are
 *  equal. */
export function sameValue(a: unknown, b: unknown): boolean {
  return alike(a, b, new Map());
}

/** Whether `a` and `b` hold the same page, their places in the source
 *  apart. */
export function pagesAlike(a: VDTPage, b: VDTPage): boolean {
  if (a === b) return true;
  if (a.width !== b.width || a.height !== b.height || a.index !== b.index) return false;
  return alike(a, b, new Map());
}

/** Whether what two documents hold beside their pages (the resolved
 *  configuration, the trim, the binding) is equal: pages alike in two
 *  documents that differ here may still paint differently. */
export function documentsAlike(a: VDTDocument, b: VDTDocument): boolean {
  if (a === b) return true;
  const x = a as unknown as Record<string, unknown>;
  const y = b as unknown as Record<string, unknown>;
  const pairs = new Map<object, object>();
  for (const key of new Set([...Object.keys(x), ...Object.keys(y)])) {
    if (UNPAINTED.has(key)) continue;
    if (!alike(x[key], y[key], pairs)) return false;
  }
  return true;
}

/** How one text became another, as one replaced stretch: what the two
 *  share at the start and at the end stands. */
export interface TextChange {
  /** Where the texts start to differ. */
  at: number;
  /** How much of the text before was replaced, and by how much. */
  removed: number;
  added: number;
}

export function changeBetween(before: string, after: string): TextChange {
  const max = Math.min(before.length, after.length);
  let at = 0;
  while (at < max && before.charCodeAt(at) === after.charCodeAt(at)) at++;
  let tail = 0;
  while (tail < max - at && before.charCodeAt(before.length - 1 - tail) === after.charCodeAt(after.length - 1 - tail)) tail++;
  return { at, removed: before.length - at - tail, added: after.length - at - tail };
}

/** An offset of the text before in the text after: one inside the
 *  replaced stretch goes to its start. */
export function offsetAfter(offset: number, change: TextChange): number {
  if (offset <= change.at) return offset;
  if (offset >= change.at + change.removed) return offset + change.added - change.removed;
  return change.at;
}
