// A long definition keeps its measured lines and their source positions.
// The first piece and every continuation own disjoint half-open ranges.
import type { VDTColumn } from '../../../../vdt.js';
import { FIT_EPS } from '../../../blocks/placement.js';
import { noteRowsWasm } from '../../wasmLayout.js';

export interface NotePiece {
  id: string;
  width: number;
  from: number;
  end: number;
}

export interface NoteQueue {
  pieces: NotePiece[];
  next: number;
}

export function remainingNotes(queue: NoteQueue): boolean {
  return queue.next < queue.pieces.length;
}

/** Consume this column in order, never skipping over an unfinished
 * definition to place a shorter one. The body and earlier reservations
 * have already been deducted from the room passed by the flow.
 */
export function takeNoteRows(
  queue: NoteQueue, column: VDTColumn, room: number, head: number, gap: number, leading: number,
): { pieces: NotePiece[]; height: number } {
  const pieces: NotePiece[] = [];
  let height = 0;
  while (remainingNotes(queue)) {
    const current = queue.pieces[queue.next]!;
    if (current.width > column.bbox.width + FIT_EPS) break;
    const before = height + (pieces.length === 0 ? head : gap);
    const left = current.end - current.from;
    const rows = noteRowsWasm(room, 0, before, leading, left)
      ?? Math.min(left, Math.trunc((room + FIT_EPS - Math.max(0, before)) / leading));
    if (!(rows > 0) || !(leading > 0) || !Number.isFinite(leading)) break;
    const end = current.from + rows;
    height = before + rows * leading;
    if (end < current.end) {
      pieces.push({ ...current, end });
      queue.pieces[queue.next] = { ...current, from: end };
      break;
    }
    pieces.push(current);
    queue.next++;
  }
  if (!remainingNotes(queue)) {
    queue.pieces.length = 0;
    queue.next = 0;
  }
  return { pieces, height };
}
