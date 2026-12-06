// What a block's measure reads and writes of the pass while it runs
// (#1824), noted for the measures kept from one pass to the next
// (`kept.ts`): the boxes that left the flow it asked about, and whether it
// left a note with the pass. This file imports nothing: the modules that
// read the boxes import it.

/** The reads and writes of one measure, and of the measures inside it. */
export interface MeasureNotes {
  /** Each box asked about (the content index of its opening marker) and
   *  whether it had left the flow. */
  flow: [start: number, left: boolean][];
  /** The measure left a note with the pass (a drop cap that could not be
   *  set, tracking on a joining script). */
  wrote: boolean;
}

let noting: MeasureNotes | undefined;

/** Note the reads and writes of `measure` in `notes`; a measure that runs
 *  inside another gives it its own. */
export function notingMeasure<T>(notes: MeasureNotes, measure: () => T): T {
  const outer = noting;
  noting = notes;
  try {
    return measure();
  } finally {
    noting = outer;
    if (outer) joinNotes(notes);
  }
}

/** The reads of a kept measure taken inside the one being noted. */
export function joinNotes(notes: MeasureNotes): void {
  if (!noting || noting === notes) return;
  for (const read of notes.flow) noting.flow.push(read);
  if (notes.wrote) noting.wrote = true;
}

/** Whether the boxes that left the flow are to be asked about a box: when
 *  one has, or when the answer is being noted (none has left yet, and one
 *  may have by the pass that takes this measure again). */
export function flowIsAsked(leftFlow: ReadonlySet<number> | undefined): leftFlow is ReadonlySet<number> {
  return leftFlow !== undefined && (leftFlow.size > 0 || noting !== undefined);
}

/** Whether the box that opens at `start` left the flow. */
export function leftTheFlow(leftFlow: ReadonlySet<number>, start: number): boolean {
  const left = leftFlow.has(start);
  noting?.flow.push([start, left]);
  return left;
}

/** `notes`, which the measure being run is about to write to: a measure
 *  that leaves a note with the pass is not kept. */
export function noted<T>(notes: T): T {
  if (noting) noting.wrote = true;
  return notes;
}
