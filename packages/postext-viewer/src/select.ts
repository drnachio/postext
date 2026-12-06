/**
 * The selection the viewer holds (#1796): an anchor and a focus in the
 * Markdown, the same place when nothing is selected. Everything that
 * changes it goes through here: what the host sets is applied (`set`),
 * what the person asks for is asked first (`ask`) and applied only when
 * the viewer holds the selection itself and no listener refused it.
 */
import { caretRect, type TextRange } from 'postext';
import type { ViewerState } from './state.js';
import type { ViewerCaret, ViewerSource } from './types.js';
import { fill } from './labels.js';
import { caretBox, leastScroll } from './caretKeys.js';
import { paintMarks } from './pages.js';
import { rectsOf } from './relayout.js';
import { rangeOf, sameCaret, sameRange, selectedText, selectionEvent } from './selection.js';

/** How a change came and what goes with it. */
export interface Change {
  source: ViewerSource;
  /** A selection was made: `select` fires when there is one, or one was
   *  cleared. */
  final?: boolean;
  /** The page under the pointer. */
  pageIndex?: number;
  /** No event and nothing announced. */
  silent?: boolean;
  /** Scroll by the least that shows the focus's line. */
  reveal?: boolean;
  /** The goal position the next move across the lines keeps. */
  goal?: number;
  originalEvent?: Event;
}

/** The caret as it is drawn, when it is (`caret: true`). */
export interface CaretDrawing {
  /** Put the element where `s.caretLine` says. */
  place(): void;
  /** Still while something happens. */
  rest(): void;
  /** The caret changed and the host was told: say its line. */
  moved(): void;
}

export interface SelectionControl {
  /** Apply a selection. */
  set(next: ViewerCaret | null, how: Change): void;
  /** The person asks for a selection. True when it was applied. */
  ask(next: ViewerCaret | null, how: Change): boolean;
  /** The pages moved (a zoom, a resize): find the caret's line again. */
  place(source?: ViewerSource | 'layout'): void;
  /** A new document was shown with the state already in it: place the
   *  caret, tell the host what differs from before, show it when asked. */
  afterDocument(before: ViewerCaret | null, rangeBefore: TextRange | null, reveal: boolean): void;
  drawing: CaretDrawing | null;
  /** Told each time the caret was placed, and by what (`editable`). */
  placed: ((source: ViewerSource | 'layout') => void) | null;
}

export function createSelection(s: ViewerState, schedule: () => void): SelectionControl {
  /** What was last asked for: a host that answers with the same place
   *  gets the goal and the scroll the move came with. */
  let pending: { next: ViewerCaret; goal?: number; reveal?: boolean } | null = null;

  const control: SelectionControl = { set, ask, place, afterDocument, drawing: null, placed: null };

  function place(source: ViewerSource | 'layout' = 'layout'): void {
    const c = s.caret;
    s.caretLine = c ? caretRect(s.doc, c.focus, { ...s.options.geometry, affinity: c.affinity }) : null;
    control.drawing?.place();
    control.placed?.(source);
  }

  function reveal(): void {
    const box = s.caretLine ? caretBox(s.layout.boxes, s.zoom, s.inset, s.caretLine) : null;
    if (!box) return;
    const { scroller } = s;
    const top = leastScroll(scroller.scrollTop, scroller.clientHeight, box.top, box.bottom);
    const left = leastScroll(scroller.scrollLeft, scroller.clientWidth, box.left, box.right);
    if (top === scroller.scrollTop && left === scroller.scrollLeft) return;
    scroller.scrollTo({ top, left, behavior: 'auto' });
    schedule();
  }

  function set(next: ViewerCaret | null, how: Change): void {
    const before = s.caret;
    const rangeBefore = s.selection;
    const asked = pending && next && sameCaret(pending.next, next) ? pending : null;
    pending = null;
    s.caret = next;
    s.caretGoal = how.goal ?? asked?.goal;
    const range = rangeOf(next);
    const changed = !sameRange(range, rangeBefore);
    if (changed) {
      const pages = new Set(s.selectionRects.keys());
      s.selection = range;
      s.selectionRects = rectsOf(s, range);
      for (const i of new Set([...pages, ...s.selectionRects.keys()])) paintMarks(s, i);
    }
    place(how.source);
    if (how.reveal ?? asked?.reveal) reveal();
    control.drawing?.rest();
    if (how.silent) return;
    if (changed) s.emit('selectionchange', selectionEvent(s, how.source, how.pageIndex));
    const made = !!how.final && (range !== null || rangeBefore !== null);
    if (made) {
      s.emit('select', selectionEvent(s, how.source, how.pageIndex));
      s.live.textContent = range ? fill(s.labels.selection, { count: range.end - range.start, text: selectedText(s.markdown, range) }) : s.labels.selectionCleared;
    }
    if (!sameCaret(before, next)) s.emit('caretchange', { caret: next, rect: s.caretLine, source: how.source });
    control.drawing?.moved();
  }

  function ask(next: ViewerCaret | null, how: Change): boolean {
    let refused = false;
    const range = rangeOf(next);
    // A host that holds the selection may answer inside its listener: its
    // answer, if it is this place, moves as the person did.
    const mine = s.options.controlledSelection && next ? { next, ...(how.goal !== undefined ? { goal: how.goal } : {}), ...(how.reveal ? { reveal: true } : {}) } : null;
    pending = mine;
    s.emit('selectionrequest', {
      anchor: next?.anchor ?? null,
      focus: next?.focus ?? null,
      affinity: next?.affinity ?? 'downstream',
      range,
      text: selectedText(s.markdown, range),
      source: how.source === 'keyboard' ? 'keyboard' : 'pointer',
      final: !!how.final,
      ...(how.pageIndex !== undefined ? { pageIndex: how.pageIndex } : {}),
      ...(how.originalEvent ? { originalEvent: how.originalEvent } : {}),
      preventDefault() {
        refused = true;
      },
      get defaultPrevented() {
        return refused;
      },
    });
    if (refused) {
      if (pending === mine) pending = null;
      return false;
    }
    if (s.options.controlledSelection) return false;
    set(next, how);
    return true;
  }

  function afterDocument(before: ViewerCaret | null, rangeBefore: TextRange | null, show: boolean): void {
    pending = null;
    place('api');
    if (show) reveal();
    if (!sameRange(rangeBefore, s.selection)) s.emit('selectionchange', selectionEvent(s, 'api'));
    if (!sameCaret(before, s.caret)) {
      control.drawing?.rest();
      s.emit('caretchange', { caret: s.caret, rect: s.caretLine, source: 'api' });
    }
  }

  return control;
}
