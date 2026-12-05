/**
 * The caret (#1790): an anchor and a focus in the Markdown that may be
 * the same place, drawn on the page, moved by the pointer and by the keys
 * of the platform, and kept in view.
 *
 * The engine answers where everything is (`caretRect`, `caretNear`,
 * `moveCaret`); this file holds what a caret is in a viewer: its element,
 * its blinking, the units a double and a triple click select by, which
 * key asks for which move, and the scroll that follows it.
 */
import { caretLineRange, caretNear, caretRect, moveCaret, wordRangeAt, type CaretAffinity, type CaretHit, type CaretMove, type CaretPosition, type TextRange } from 'postext';
import type { ViewerState } from './state.js';
import type { CaretInput, ViewerCaret } from './types.js';
import { fill } from './labels.js';
import { caretBox, keyMove, leastScroll, nearestPagePoint, type KeyMove } from './caretKeys.js';
import { ordered } from './selection.js';

export interface CaretHooks {
  /** Paint a selection and tell the host (`final`: it was made). */
  setSelection(range: TextRange | null, final: boolean): void;
  schedule(): void;
}

interface How {
  /** A selection was made: `select` fires when there is one. */
  final?: boolean;
  /** Scroll the caret into view, by the least that shows its line. */
  reveal?: boolean;
  /** The goal position the next move across the lines keeps. */
  goal?: number;
}

export interface CaretControl {
  /** The caret as a host gives it, whole. */
  read(given: CaretInput | number | null): ViewerCaret | null;
  set(next: ViewerCaret | null, how?: How): void;
  /** The pages moved (a zoom, a resize): put the caret where it is now. */
  place(): void;
  /** A new document was shown: place the caret, tell the host if it is
   *  another one than `before`, and show it when asked. */
  afterDocument(before: ViewerCaret | null, reveal: boolean): void;
  /** A press on a page. False when it is not the caret's (no text). */
  down(e: PointerEvent): boolean;
  move(e: PointerEvent): void;
  /** The press ended; true when it was a drag. */
  up(): boolean;
  /** A key; true when it was the caret's. */
  key(e: KeyboardEvent): boolean;
  destroy(): void;
}

const same = (a: ViewerCaret | null, b: ViewerCaret | null) =>
  a === b || (!!a && !!b && a.anchor === b.anchor && a.focus === b.focus && a.affinity === b.affinity);

export function createCaret(s: ViewerState, hooks: CaretHooks): CaretControl {
  const own = s.root.ownerDocument;
  const el = own.createElement('div');
  el.className = 'pv-caret';
  el.setAttribute('aria-hidden', 'true');
  let idle = 0;
  let line = '';
  /** The unit a press selects by, and what it took first. */
  let drag: { unit: 'char' | 'word' | 'block'; base: TextRange; x: number; y: number; dragged: boolean } | null = null;
  let last = { time: 0, x: 0, y: 0, count: 0 };

  const geometry = () => ({ ...s.options.geometry, ...(s.markdown !== undefined ? { markdown: s.markdown } : {}) });
  const focusOf = (c: ViewerCaret): CaretPosition => ({ offset: c.focus, affinity: c.affinity });

  /** Still while something happens; blinking again half a second later. */
  const rest = () => {
    el.classList.remove('pv-blink');
    clearTimeout(idle);
    idle = own.defaultView!.setTimeout(() => el.classList.add('pv-blink'), 500);
  };

  const place = () => {
    const c = s.caret;
    s.caretLine = c ? caretRect(s.doc, c.focus, { ...s.options.geometry, affinity: c.affinity }) : null;
    const view = s.caretLine ? s.views[s.caretLine.pageIndex] : undefined;
    if (!c || !s.caretLine || !view) {
      el.remove();
      return;
    }
    const { from, to } = s.caretLine;
    const z = s.zoom;
    const dx = to.x - from.x;
    const dy = to.y - from.y;
    // On the device's pixels where it stands upright, so it is as sharp
    // as it is thin.
    const ratio = own.defaultView?.devicePixelRatio || 1;
    const snap = (v: number) => (Math.abs(dx) < 1e-6 ? Math.round(v * ratio) / ratio : v);
    el.style.left = `${snap((from.x - s.inset) * z)}px`;
    el.style.top = `${(from.y - s.inset) * z}px`;
    el.style.height = `${Math.hypot(dx, dy) * z}px`;
    el.style.transform = `translateX(-50%) rotate(${(Math.atan2(dy, dx) * 180) / Math.PI - 90}deg)`;
    el.classList.toggle('pv-caret-range', c.anchor !== c.focus);
    if (el.parentNode !== view.element) view.element.appendChild(el);
  };

  const reveal = () => {
    const box = s.caretLine ? caretBox(s.layout.boxes, s.zoom, s.inset, s.caretLine) : null;
    if (!box) return;
    const { scroller } = s;
    const top = leastScroll(scroller.scrollTop, scroller.clientHeight, box.top, box.bottom);
    const left = leastScroll(scroller.scrollLeft, scroller.clientWidth, box.left, box.right);
    if (top === scroller.scrollTop && left === scroller.scrollLeft) return;
    scroller.scrollTo({ top, left, behavior: 'auto' });
    hooks.schedule();
  };

  /** Tell a reader of the screen the line the caret came to. */
  const announce = () => {
    const c = s.caret;
    if (!c || c.anchor !== c.focus) return;
    const range = caretLineRange(s.doc, focusOf(c), geometry());
    const key = range ? `${range.start}:${range.end}` : '';
    if (key === line) return;
    line = key;
    if (range?.text) s.live.textContent = fill(s.labels.caretLine ?? '{text}', { text: range.text });
  };

  const set = (next: ViewerCaret | null, how: How = {}) => {
    const before = s.caret;
    s.caret = next;
    s.caretGoal = how.goal;
    const range = next && next.anchor !== next.focus ? ordered(next.anchor, next.focus) : null;
    hooks.setSelection(range, !!how.final && (range !== null || s.selection !== null));
    place();
    if (how.reveal) reveal();
    rest();
    if (!same(before, next)) s.emit('caretchange', { caret: next, rect: s.caretLine });
    announce();
  };

  const read = (given: CaretInput | number | null): ViewerCaret | null => {
    if (given === null) return null;
    if (typeof given === 'number') return { anchor: given, focus: given, affinity: 'downstream' };
    return { anchor: given.anchor ?? given.focus, focus: given.focus, affinity: given.affinity ?? 'downstream' };
  };

  // --- the pointer -------------------------------------------------------

  const hitAt = (e: PointerEvent, near: boolean): CaretHit | null => {
    const r = s.track.getBoundingClientRect();
    const at = nearestPagePoint(s.layout.boxes, s.zoom, s.inset, e.clientX - r.left, e.clientY - r.top, near);
    return at ? caretNear(s.doc, at.pageIndex, at.x, at.y, geometry()) : null;
  };

  /** The word or the paragraph a hit is in; the hit itself where there is
   *  neither. */
  const unitAt = (unit: 'word' | 'block', hit: CaretHit): TextRange => {
    const block = s.doc.blocks.find((b) => b.id === hit.blockId);
    const within = block?.sourceStart !== undefined && block.sourceEnd !== undefined ? { start: block.sourceStart, end: block.sourceEnd } : undefined;
    if (unit === 'block') return within ?? { start: hit.offset, end: hit.offset };
    const word = s.markdown !== undefined ? wordRangeAt(s.markdown, hit.offset, { locale: s.doc.config?.locale, within }) : null;
    return word ?? { start: hit.offset, end: hit.offset };
  };

  const down = (e: PointerEvent): boolean => {
    const hit = hitAt(e, false);
    if (!hit) return false;
    const again = e.timeStamp - last.time < 500 && Math.hypot(e.clientX - last.x, e.clientY - last.y) < 5;
    last = { time: e.timeStamp, x: e.clientX, y: e.clientY, count: again ? (last.count % 3) + 1 : 1 };
    const affinity: CaretAffinity = hit.affinity ?? 'downstream';
    if (last.count === 1) {
      const anchor = e.shiftKey && s.caret ? s.caret.anchor : hit.offset;
      drag = { unit: 'char', base: { start: anchor, end: anchor }, x: e.clientX, y: e.clientY, dragged: false };
      set({ anchor, focus: hit.offset, affinity });
    } else {
      const unit = last.count === 2 ? 'word' : 'block';
      const base = unitAt(unit, hit);
      drag = { unit, base, x: e.clientX, y: e.clientY, dragged: false };
      set({ anchor: base.start, focus: base.end, affinity: 'upstream' });
    }
    return true;
  };

  const move = (e: PointerEvent) => {
    if (!drag) return;
    if (!drag.dragged && Math.hypot(e.clientX - drag.x, e.clientY - drag.y) < 3) return;
    const hit = hitAt(e, true);
    if (!hit) return;
    drag.dragged = true;
    const { base } = drag;
    if (drag.unit === 'char') {
      set({ anchor: base.start, focus: hit.offset, affinity: hit.affinity ?? 'downstream' });
      return;
    }
    // By words or by paragraphs: from the far end of what the press took.
    const unit = unitAt(drag.unit, hit);
    if (unit.start < base.start) set({ anchor: base.end, focus: unit.start, affinity: 'downstream' });
    else set({ anchor: base.start, focus: Math.max(unit.end, base.end), affinity: 'upstream' });
  };

  const up = (): boolean => {
    if (!drag) return false;
    const { dragged } = drag;
    const selected = (dragged || drag.unit !== 'char') && !!s.caret && s.caret.anchor !== s.caret.focus;
    drag = null;
    if (selected) set(s.caret, { final: true });
    return dragged;
  };

  // --- the keys ----------------------------------------------------------

  /** The first place of the page in view, for a caret the keyboard starts. */
  const opening = (): ViewerCaret | null => {
    for (let i = s.pageIndex; i < s.doc.pages.length; i++) {
      const hit = caretNear(s.doc, i, 0, 0, geometry());
      if (hit) return { anchor: hit.offset, focus: hit.offset, affinity: 'downstream' };
    }
    return null;
  };

  /** A view up or down: the place a view's height from the caret. */
  const byView = (c: ViewerCaret, step: 1 | -1): CaretPosition => {
    const box = s.caretLine ? caretBox(s.layout.boxes, s.zoom, s.inset, s.caretLine) : null;
    const edge = moveCaret(s.doc, s.markdown ?? '', focusOf(c), step > 0 ? 'textEnd' : 'textStart', s.options.geometry);
    if (!box) return edge;
    const delta = step * Math.max(40, s.scroller.clientHeight - 48);
    const x = (box.left + box.right) / 2;
    const y = (box.top + box.bottom) / 2 + delta;
    const at = nearestPagePoint(s.layout.boxes, s.zoom, s.inset, x, y, true);
    let hit = at ? caretNear(s.doc, at.pageIndex, at.x, at.y, geometry()) : null;
    // A page without text: the next one that has some.
    for (let i = (at?.pageIndex ?? -1) + step; !hit && at && i >= 0 && i < s.doc.pages.length; i += step) {
      hit = caretNear(s.doc, i, at.x, step > 0 ? 0 : s.doc.pages[i]!.height, geometry());
    }
    const limit = Math.max(0, s.layout.height - s.scroller.clientHeight);
    s.scroller.scrollTop = Math.max(0, Math.min(limit, s.scroller.scrollTop + delta));
    hooks.schedule();
    // Nowhere further that way: the edge of the text.
    if (!hit || (step > 0 ? hit.offset <= c.focus : hit.offset >= c.focus)) return edge;
    return { offset: hit.offset, affinity: hit.affinity ?? 'downstream' };
  };

  const key = (e: KeyboardEvent): boolean => {
    const page = s.doc.pages[s.caretLine?.pageIndex ?? s.pageIndex];
    const asked: KeyMove | null = keyMove(e, page?.flow);
    if (!asked) return false;
    const c = s.caret ?? opening();
    if (!c) return false;
    if (!s.caret) {
      // The first key puts the caret on the page; the next ones move it.
      set(c, { reveal: true });
      return true;
    }
    const range = ordered(c.anchor, c.focus);
    const collapsed = c.anchor === c.focus;
    if (asked.kind === 'all') {
      const text = s.options.geometry;
      const start = moveCaret(s.doc, s.markdown ?? '', focusOf(c), 'textStart', text);
      const end = moveCaret(s.doc, s.markdown ?? '', focusOf(c), 'textEnd', text);
      set({ anchor: start.offset, focus: end.offset, affinity: 'upstream' }, { final: true });
      return true;
    }
    if (asked.kind === 'collapse') {
      if (collapsed) return false;
      set({ anchor: c.focus, focus: c.focus, affinity: c.affinity }, { final: true, reveal: true });
      return true;
    }
    const extend = e.shiftKey;
    if (!extend && !collapsed && asked.collapses) {
      // An arrow along the line with a selection: its near end.
      const at = asked.backward ? range.start : range.end;
      set({ anchor: at, focus: at, affinity: asked.backward ? 'downstream' : 'upstream' }, { final: true, reveal: true });
      return true;
    }
    // Any other move without Shift starts from the selection's end on
    // the side it goes to.
    const from: CaretPosition = extend || collapsed ? focusOf(c) : { offset: asked.backward ? range.start : range.end, affinity: asked.backward ? 'downstream' : 'upstream' };
    let to: CaretPosition & { goal?: number };
    if (asked.kind === 'view') to = byView({ ...c, focus: from.offset, affinity: from.affinity ?? c.affinity }, asked.backward ? -1 : 1);
    else to = moveCaret(s.doc, s.markdown ?? '', from, asked.move as CaretMove, { ...s.options.geometry, ...(asked.across ? { goal: s.caretGoal } : {}), wordStop: asked.wordStop });
    set({ anchor: extend ? c.anchor : to.offset, focus: to.offset, affinity: to.affinity ?? 'downstream' }, { final: true, reveal: true, goal: to.goal });
    return true;
  };

  const onFocus = () => {
    s.root.classList.add('pv-focused');
    rest();
  };
  const onBlur = () => s.root.classList.remove('pv-focused');
  s.root.addEventListener('focus', onFocus);
  s.root.addEventListener('blur', onBlur);
  if (own.activeElement === s.root) onFocus();

  return {
    read,
    set,
    place,
    afterDocument(before, show) {
      place();
      if (show) reveal();
      if (!same(before, s.caret)) {
        rest();
        s.emit('caretchange', { caret: s.caret, rect: s.caretLine });
      }
    },
    down,
    move,
    up,
    key,
    destroy() {
      clearTimeout(idle);
      s.root.removeEventListener('focus', onFocus);
      s.root.removeEventListener('blur', onBlur);
      el.remove();
    },
  };
}
