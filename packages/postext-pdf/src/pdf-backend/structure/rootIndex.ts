/**
 * Indexed view of `tree.root.kids` for one chapter's {@link StructureFlow}:
 * keeps O(1) top-level element lookup, O(1)/O(log H) nearest heading queries,
 * and O(1)/O(log R) ordered float-run placement so composed pages with many
 * frames scale linearly instead of scanning `root.kids` on every frame (#2402).
 */

import type { StructElem, StructTree } from './tagging.js';

type Kid = StructElem['kids'][number];

interface TopHeadingBounds {
  first: number;
  last: number;
}

interface OrderedRun {
  first: StructElem;
  last: StructElem;
  /** True once a non-ordered float interleaved inside this anchor's run and
   *  the exact fallback scan must be used for subsequent ordered floats. */
  broken?: boolean;
}

/** Placement plan computed before a float paints its elements. */
export interface FloatPlan {
  readonly at: number | undefined;
  readonly anchor: StructElem | null;
  readonly readAt: number | undefined;
  readonly runStart: number;
  readonly runEnd: number;
  readonly runTracked: boolean;
}

/** First index `i` in sorted `arr` where `arr[i] >= target` (or `arr.length`). */
function lowerBound(arr: readonly number[], target: number): number {
  let lo = 0;
  let hi = arr.length;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (arr[mid]! < target) lo = mid + 1;
    else hi = mid;
  }
  return lo;
}

export class RootIndex {
  private readonly root: StructElem;
  private readonly elemIndex = new Map<StructElem, number>();
  private syncedLen: number;
  private rootVersion: number;
  /** First and last heading levels inside each top-level element of this flow. */
  private readonly topHeadings = new Map<StructElem, TopHeadingBounds>();
  /** Sorted indices in `root.kids` whose element appears in {@link topHeadings}. */
  private headingIndices: number[] = [];
  /** The text blocks tagged so far, in reading order, with the content
   *  index each came from: where floats are placed. */
  private readonly flow: Array<{ index: number; elem: StructElem }> = [];
  private flowMonotonic = true;
  /** The last float placed after each top-level element, so floats
   *  anchored to one paragraph keep their order. */
  private readonly lastPlacedAfter = new Map<StructElem, StructElem>();
  /** The top-level elements a float added that was read in reading
   *  order (`readFloat`'s `readAt`): its anchor (null: before all the
   *  text) and its place in that order. */
  private readonly readKeys = new Map<StructElem, { anchor: StructElem | null; key: number }>();
  /** Contiguous sorted run of `readAt` floats for each anchor. */
  private readonly runs = new Map<StructElem | null, OrderedRun>();

  constructor(private readonly tree: StructTree) {
    this.root = tree.root;
    this.syncedLen = this.root.kids.length;
    this.rootVersion = tree.rootKidsVersion;
  }

  /** Sync any top-level kids appended to `root.kids` since the last check. */
  private sync(): void {
    const kids = this.root.kids;
    if (this.rootVersion !== this.tree.rootKidsVersion || kids.length < this.syncedLen) {
      this.rebuild();
      return;
    }
    for (let i = this.syncedLen; i < kids.length; i++) {
      const kid = kids[i]!;
      if (kid.kind === 'elem') this.elemIndex.set(kid.elem, i);
    }
    this.syncedLen = kids.length;
  }

  private rebuild(): void {
    const kids = this.root.kids;
    this.elemIndex.clear();
    this.headingIndices = [];
    for (let i = 0; i < kids.length; i++) {
      const kid = kids[i]!;
      if (kid.kind !== 'elem') continue;
      this.elemIndex.set(kid.elem, i);
      if (this.topHeadings.has(kid.elem)) this.headingIndices.push(i);
    }
    this.syncedLen = kids.length;
    this.rootVersion = this.tree.rootKidsVersion;
  }

  /** The top-level element of `elem` (its ancestor that is a kid of the
   *  document). */
  private topOf(elem: StructElem): StructElem {
    let top = elem;
    while (top.parent && top.parent !== this.root) top = top.parent;
    return top;
  }

  private kidIndex(elem: StructElem): number {
    this.sync();
    return this.elemIndex.get(elem) ?? -1;
  }

  private inRun(kid: Kid, anchor: StructElem | null): boolean {
    return kid.kind === 'elem' && this.readKeys.get(kid.elem)?.anchor === anchor;
  }

  private readKey(kid: Kid): number | undefined {
    return kid.kind === 'elem' ? this.readKeys.get(kid.elem)?.key : undefined;
  }

  /** Record a text block of the flow (not of a float) where floats can be
   *  read after it. */
  recordFlow(contentIndex: number, elem: StructElem): void {
    const n = this.flow.length;
    if (n > 0 && contentIndex < this.flow[n - 1]!.index) this.flowMonotonic = false;
    this.flow.push({ index: contentIndex, elem });
  }

  /** Record a heading tagged at `level` inside `elem`. */
  recordHeading(elem: StructElem, level: number): void {
    const top = this.topOf(elem);
    const entry = this.topHeadings.get(top);
    if (entry) {
      entry.last = level;
      return;
    }
    this.topHeadings.set(top, { first: level, last: level });
    const idx = this.kidIndex(top);
    if (idx < 0) return;
    const hs = this.headingIndices;
    if (hs.length === 0 || idx > hs[hs.length - 1]!) {
      hs.push(idx);
      return;
    }
    const pos = lowerBound(hs, idx);
    if (hs[pos] !== idx) hs.splice(pos, 0, idx);
  }

  /** Level of the last heading before `place` (0 when none) and the first
   *  heading from `place` on (undefined when none). */
  headingsAround(place: number): { before: number; next: number | undefined } {
    const hs = this.headingIndices;
    if (hs.length === 0) return { before: 0, next: undefined };
    this.sync();
    const kids = this.root.kids;
    if (place > hs[hs.length - 1]!) {
      const kid = kids[hs[hs.length - 1]!]!;
      const before = kid.kind === 'elem' ? (this.topHeadings.get(kid.elem)?.last ?? 0) : 0;
      return { before, next: undefined };
    }
    const k = lowerBound(hs, place);
    let before = 0;
    if (k > 0) {
      const kid = kids[hs[k - 1]!]!;
      if (kid.kind === 'elem') before = this.topHeadings.get(kid.elem)?.last ?? 0;
    }
    let next: number | undefined;
    if (k < hs.length) {
      const kid = kids[hs[k]!]!;
      if (kid.kind === 'elem') next = this.topHeadings.get(kid.elem)?.first;
    }
    return { before, next };
  }

  /** Move the top-level kids added from `start` on into `target` (`readInto`). */
  moveInto(target: StructElem, start: number): void {
    this.sync();
    const kids = this.root.kids;
    if (kids.length === start) return;
    const moved = kids.splice(start);
    this.syncedLen = kids.length;
    while (this.headingIndices.length > 0 && this.headingIndices[this.headingIndices.length - 1]! >= start) {
      this.headingIndices.pop();
    }
    const targetTop = this.topOf(target);
    let targetAddedHeading = false;
    for (const kid of moved) {
      if (kid.kind === 'elem') {
        this.elemIndex.delete(kid.elem);
        const h = this.topHeadings.get(kid.elem);
        if (h) {
          this.topHeadings.delete(kid.elem);
          const cur = this.topHeadings.get(targetTop);
          if (cur) cur.last = h.last;
          else {
            this.topHeadings.set(targetTop, { first: h.first, last: h.last });
            targetAddedHeading = true;
          }
        }
        kid.elem.parent = target;
      }
      target.kids.push(kid);
    }
    if (targetAddedHeading) {
      const idx = this.kidIndex(targetTop);
      if (idx >= 0) {
        const pos = lowerBound(this.headingIndices, idx);
        if (this.headingIndices[pos] !== idx) this.headingIndices.splice(pos, 0, idx);
      }
    }
  }

  /** Compute where a float with `index` (and optional `readAt`) should land
   *  among `root.kids`. */
  planPlacement(index: number | undefined, readAt: number | undefined): FloatPlan {
    if (index === undefined) {
      return { at: undefined, anchor: null, readAt, runStart: 0, runEnd: 0, runTracked: false };
    }
    this.sync();
    const anchor = this.anchorOf(index) ?? null;
    const base = this.readingPlaceFor(anchor);
    if (readAt === undefined) {
      return { at: base, anchor, readAt, runStart: base, runEnd: base, runTracked: false };
    }
    const kids = this.root.kids;
    const run = this.runs.get(anchor);
    if (!run) {
      return { at: base, anchor, readAt, runStart: base, runEnd: base, runTracked: true };
    }
    if (!run.broken) {
      const s = this.kidIndex(run.first);
      const e = this.kidIndex(run.last) + 1;
      if (s >= 0 && e === base) {
        const lastKey = this.readKey(kids[e - 1]!);
        if (lastKey !== undefined && lastKey <= readAt) {
          return { at: e, anchor, readAt, runStart: s, runEnd: e, runTracked: true };
        }
        let lo = s;
        let hi = e;
        while (lo < hi) {
          const mid = (lo + hi) >> 1;
          const key = this.readKey(kids[mid]!);
          if (key !== undefined && key <= readAt) lo = mid + 1;
          else hi = mid;
        }
        return { at: lo, anchor, readAt, runStart: s, runEnd: e, runTracked: true };
      }
      if (anchor === null && (base === 0 || !this.inRun(kids[base - 1]!, null))) {
        return { at: base, anchor, readAt, runStart: base, runEnd: base, runTracked: true };
      }
    }
    // Fallback when a non-ordered float intervened inside an anchor's run.
    let s = base;
    let e = base;
    if (anchor) {
      s = this.kidIndex(anchor) + 1;
      while (s < e && !this.inRun(kids[s]!, anchor)) s++;
      while (e < kids.length && this.inRun(kids[e]!, anchor)) e++;
    } else {
      while (s > 0 && this.inRun(kids[s - 1]!, null)) s--;
    }
    let place = s;
    for (let i = s; i < e; i++) {
      const key = this.readKey(kids[i]!);
      if (key !== undefined && key <= readAt) place = i + 1;
    }
    return { at: s === e ? base : place, anchor, readAt, runStart: s, runEnd: e, runTracked: false };
  }

  /** Move the top-level kids painted from `start` on to `plan.at` and update
   *  the placement and heading indices. */
  commitPlacement(plan: FloatPlan, start: number): void {
    const kids = this.root.kids;
    if (plan.at === undefined || kids.length === start) {
      this.sync();
      return;
    }
    const at = plan.at;
    const count = kids.length - start;
    if (at < start) {
      const added = kids.splice(start);
      kids.splice(at, 0, ...added);
      this.reindexAfterMove(at, start, count);
    } else {
      this.sync();
    }
    const { anchor, readAt } = plan;
    if (readAt !== undefined) {
      let firstElem: StructElem | undefined;
      let lastElem: StructElem | undefined;
      for (let i = at; i < at + count; i++) {
        const kid = kids[i]!;
        if (kid.kind === 'elem') {
          this.readKeys.set(kid.elem, { anchor, key: readAt });
          firstElem ??= kid.elem;
          lastElem = kid.elem;
        }
      }
      if (plan.runTracked && firstElem && lastElem) {
        const existing = this.runs.get(anchor);
        if (!existing || plan.runStart === plan.runEnd) {
          this.runs.set(anchor, { first: firstElem, last: lastElem });
        } else {
          if (at === plan.runStart) existing.first = firstElem;
          if (at === plan.runEnd) existing.last = lastElem;
        }
        if (anchor) this.lastPlacedAfter.set(anchor, this.runs.get(anchor)!.last);
      } else {
        const existing = this.runs.get(anchor);
        if (existing) existing.broken = true;
        if (anchor) {
          let end = at + count;
          while (end < kids.length && this.inRun(kids[end]!, anchor)) end++;
          const last = kids[end - 1];
          if (last && last.kind === 'elem') this.lastPlacedAfter.set(anchor, last.elem);
        }
      }
      return;
    }
    const lastAdded = kids[at + count - 1]!;
    if (anchor && lastAdded.kind === 'elem') this.lastPlacedAfter.set(anchor, lastAdded.elem);
  }

  private reindexAfterMove(at: number, start: number, count: number): void {
    if (this.rootVersion !== this.tree.rootKidsVersion) {
      this.rebuild();
      return;
    }
    const kids = this.root.kids;
    for (let i = at; i < kids.length; i++) {
      const kid = kids[i]!;
      if (kid.kind === 'elem') this.elemIndex.set(kid.elem, i);
    }
    this.syncedLen = kids.length;
    const hs = this.headingIndices;
    if (hs.length === 0 || hs[hs.length - 1]! < at) return;
    const k = lowerBound(hs, at);
    const shiftLeft = start - at;
    const movedLeft: number[] = [];
    const movedRight: number[] = [];
    for (let i = k; i < hs.length; i++) {
      const h = hs[i]!;
      if (h < start) movedRight.push(h + count);
      else movedLeft.push(h - shiftLeft);
    }
    hs.length = k;
    for (const h of movedLeft) hs.push(h);
    for (const h of movedRight) hs.push(h);
  }

  /** The top-level element of the last text block tagged whose content
   *  index is at most `contentIndex`. */
  private anchorOf(contentIndex: number): StructElem | undefined {
    const flow = this.flow;
    const n = flow.length;
    if (n === 0) return undefined;
    if (this.flowMonotonic) {
      if (flow[n - 1]!.index <= contentIndex) return this.topOf(flow[n - 1]!.elem);
      if (flow[0]!.index > contentIndex) return undefined;
      let lo = 0;
      let hi = n - 1;
      while (lo < hi) {
        const mid = (lo + hi + 1) >> 1;
        if (flow[mid]!.index <= contentIndex) lo = mid;
        else hi = mid - 1;
      }
      return this.topOf(flow[lo]!.elem);
    }
    for (let i = n - 1; i >= 0; i--) {
      if (flow[i]!.index <= contentIndex) return this.topOf(flow[i]!.elem);
    }
    return undefined;
  }

  /** Where, among the document's kids, a float anchored to `anchor` is read:
   *  after its anchor and the floats already read after it, or ahead of the
   *  first block when it comes before all the text. */
  private readingPlaceFor(anchor: StructElem | null): number {
    if (anchor) {
      const after = this.kidIndex(this.lastPlacedAfter.get(anchor) ?? anchor);
      return after >= 0 ? after + 1 : this.root.kids.length;
    }
    const first = this.flow[0] ? this.kidIndex(this.topOf(this.flow[0].elem)) : -1;
    return first >= 0 ? first : this.root.kids.length;
  }
}
