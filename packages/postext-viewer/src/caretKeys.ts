/**
 * The caret's arithmetic (#1790), pure so that it is tested without a
 * browser: which move a key asks for on each platform and in each writing
 * mode, the caret's box on the scroll track, the least scroll that shows
 * it, and the page point nearest a point off the pages.
 */
import type { CaretLine, CaretMove, VDTPage } from 'postext';
import type { PageBox } from './layout.js';

/** What a key asks of the caret. */
export interface KeyMove {
  /** A move of `moveCaret`, a view up or down, everything selected, or
   *  the selection collapsed to its focus. */
  kind: 'move' | 'view' | 'all' | 'collapse';
  move?: CaretMove;
  /** It goes towards the start of the text: without Shift, a move from a
   *  selection starts at the selection's end on that side. */
  backward: boolean;
  /** An arrow along the line: without Shift it collapses a selection to
   *  its end on that side and goes no further. */
  collapses: boolean;
  /** A move across the lines: it keeps the goal position. */
  across: boolean;
  /** Where a word move forwards stops, as the platform does. */
  wordStop: 'end' | 'start';
}

type Keys = Pick<KeyboardEvent, 'key' | 'altKey' | 'ctrlKey' | 'metaKey'>;

/** Whether the keys are a Mac's: Option moves by words and Command to the
 *  edges, where the others use Ctrl. */
export function isMac(): boolean {
  if (typeof navigator === 'undefined') return false;
  return /Mac|iP(hone|ad|od)/.test(navigator.platform || navigator.userAgent);
}

/**
 * The move a key asks for on a page set in `flow` (`VDTPage.flow`), or
 * null when the key is not the caret's. Arrows mean what they point at on
 * the sheet: along the line they move by a character, a word (Option, or
 * Ctrl off the Mac) or to the line's edge (Command); across the lines by a
 * line, a paragraph or to the edge of the text. Home and End go to the
 * edges of the line, and of the text with Command or Ctrl.
 */
export function keyMove(e: Keys, flow: VDTPage['flow'], mac = isMac()): KeyMove | null {
  // Keys the browser or the system keeps.
  if (mac ? e.ctrlKey || (e.altKey && e.metaKey) : e.altKey || e.metaKey) return null;
  const vertical = flow?.writingMode === 'vertical-rl';
  const rtl = flow?.writingMode === 'horizontal-tb' && flow.direction === 'rtl';
  const byWord = mac ? e.altKey : e.ctrlKey;
  const toEdge = mac ? e.metaKey : e.ctrlKey;
  const wordStop = mac ? 'end' as const : 'start' as const;
  const to = (move: CaretMove, backward: boolean, more: Partial<KeyMove> = {}): KeyMove =>
    ({ kind: 'move', move, backward, collapses: false, across: false, wordStop, ...more });
  switch (e.key) {
    case 'ArrowLeft': case 'ArrowRight': case 'ArrowUp': case 'ArrowDown': {
      const arrow = e.key.slice(5) as 'Left' | 'Right' | 'Up' | 'Down';
      const along = vertical ? arrow === 'Up' || arrow === 'Down' : arrow === 'Left' || arrow === 'Right';
      const backward = vertical ? arrow === 'Up' || arrow === 'Right' : arrow === 'Up' || arrow === (rtl ? 'Right' : 'Left');
      if (mac && e.metaKey) return to(along ? (backward ? 'lineStart' : 'lineEnd') : backward ? 'textStart' : 'textEnd', backward);
      if (byWord) return to(`word${arrow}`, backward);
      return to(arrow.toLowerCase() as CaretMove, backward, { collapses: along, across: !along });
    }
    case 'Home': case 'End': {
      const backward = e.key === 'Home';
      return to(toEdge ? (backward ? 'textStart' : 'textEnd') : backward ? 'lineStart' : 'lineEnd', backward);
    }
    case 'PageUp': case 'PageDown':
      return { kind: 'view', backward: e.key === 'PageUp', collapses: false, across: true, wordStop };
    case 'a': case 'A':
      return toEdge && !e.altKey ? { kind: 'all', backward: false, collapses: false, across: false, wordStop } : null;
    case 'Escape':
      return mac && e.metaKey ? null : { kind: 'collapse', backward: false, collapses: false, across: false, wordStop };
    default:
      return null;
  }
}

/** A caret's bounds on the scroll track, in CSS px. */
export function caretBox(boxes: readonly PageBox[], zoom: number, inset: number, line: CaretLine): { left: number; right: number; top: number; bottom: number } | null {
  const b = boxes[line.pageIndex];
  if (!b) return null;
  const x1 = b.left + (line.from.x - inset) * zoom;
  const x2 = b.left + (line.to.x - inset) * zoom;
  const y1 = b.top + (line.from.y - inset) * zoom;
  const y2 = b.top + (line.to.y - inset) * zoom;
  return { left: Math.min(x1, x2), right: Math.max(x1, x2), top: Math.min(y1, y2), bottom: Math.max(y1, y2) };
}

/** The scroll nearest `scroll` that shows `[from, to]` in a view `view`
 *  long, with a margin round it: `scroll` itself when it already does. */
export function leastScroll(scroll: number, view: number, from: number, to: number, margin = Math.min(24, view / 4)): number {
  if (from - margin < scroll) return Math.max(0, from - margin);
  if (to + margin > scroll + view) return to + margin - view;
  return scroll;
}

/**
 * The page under a track point, in sheet px; with `near`, off the pages
 * the nearest point of the nearest page, as a drag that leaves a page
 * goes on selecting on it.
 */
export function nearestPagePoint(boxes: readonly PageBox[], zoom: number, inset: number, x: number, y: number, near: boolean): { pageIndex: number; x: number; y: number } | null {
  let best = -1;
  let least = Infinity;
  for (let i = 0; i < boxes.length; i++) {
    const b = boxes[i]!;
    const dy = y < b.top ? b.top - y : y > b.top + b.height ? y - b.top - b.height : 0;
    const dx = x < b.left ? b.left - x : x > b.left + b.width ? x - b.left - b.width : 0;
    if (dx === 0 && dy === 0) {
      best = i;
      least = 0;
      break;
    }
    // Down the column of pages the nearest is the one across the gap.
    const d = dy * 4 + dx;
    if (near && d < least) {
      least = d;
      best = i;
    }
  }
  const b = boxes[best];
  if (!b) return null;
  const px = Math.max(b.left, Math.min(b.left + b.width, x));
  const py = Math.max(b.top, Math.min(b.top + b.height, y));
  return { pageIndex: best, x: (px - b.left) / zoom + inset, y: (py - b.top) / zoom + inset };
}
