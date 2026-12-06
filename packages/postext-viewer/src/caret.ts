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
import { caretLineRange, caretNear, moveCaret, wordRangeAt, type CaretAffinity, type CaretHit, type CaretMove, type CaretPosition, type TextRange } from 'postext';
import type { ViewerState } from './state.js';
import type { ViewerCaret } from './types.js';
import { fill } from './labels.js';
import { caretBox, keyMove, nearestPagePoint, type KeyMove } from './caretKeys.js';
import { trackToPage } from './layout.js';
import { ordered, sameCaret } from './selection.js';
import type { Change, SelectionControl } from './select.js';

export interface CaretControl {
  /** A press on a page, the `clicks`-th of its run. False when it is not
   *  the caret's (no text). */
  down(e: PointerEvent, clicks: number): boolean;
  /** The word a double click there takes; null when there is none. */
  word(e: PointerEvent): TextRange | null;
  /** The pointer moved with the press held; true once it is a drag. */
  move(e: PointerEvent): boolean;
  /** The press ended; true when it was a drag. */
  up(e: PointerEvent): boolean;
  /** A key; true when it was the caret's. */
  key(e: KeyboardEvent): boolean;
  /** Whether a key is one the caret moves by. */
  wants(e: KeyboardEvent): boolean;
  destroy(): void;
}

/** The caret is drawn this long, then not drawn as long, while it blinks. */
const BLINK_MS = 530;

export function createCaret(s: ViewerState, sel: SelectionControl, schedule: () => void): CaretControl {
  const own = s.root.ownerDocument;
  const el = own.createElement('div');
  el.className = 'pv-caret';
  el.setAttribute('aria-hidden', 'true');
  let idle = 0;
  let blink = 0;
  let line = '';
  /** The unit a press selects by, what it took first, and what was last
   *  asked for. */
  let drag: { unit: 'char' | 'word' | 'block'; base: TextRange; x: number; y: number; dragged: boolean; asked: ViewerCaret | null } | null = null;

  const geometry = () => ({ ...s.options.geometry, ...(s.markdown !== undefined ? { markdown: s.markdown } : {}) });
  const focusOf = (c: ViewerCaret): CaretPosition => ({ offset: c.focus, affinity: c.affinity });

  const win = own.defaultView!;
  const calm = typeof win.matchMedia === 'function' ? win.matchMedia('(prefers-reduced-motion: reduce)') : null;
  /** No blinking: the caret stands, drawn. */
  const stand = () => {
    el.classList.remove('pv-blink', 'pv-off');
    clearTimeout(idle);
    clearInterval(blink);
  };
  /** Still while something happens; blinking again half a second later.
   *  The blink is a class a timer turns on and off, not an animation: an
   *  animation that runs has the page make a frame on every tick, and a
   *  browser then keeps the layout a key asked for from the page until
   *  the frame after the key is done, a frame late (#1803). */
  const rest = () => {
    stand();
    idle = win.setTimeout(() => {
      el.classList.add('pv-blink');
      blink = win.setInterval(() => {
        // Not turned off for a person who asked for less motion.
        el.classList.toggle('pv-off', !calm?.matches && !el.classList.contains('pv-off'));
      }, BLINK_MS);
    }, 500);
  };

  const place = () => {
    const c = s.caret;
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

  sel.drawing = { place, rest, moved: announce };

  // --- the pointer -------------------------------------------------------

  const hitAt = (e: PointerEvent, near: boolean): CaretHit | null => {
    const r = s.track.getBoundingClientRect();
    const at = nearestPagePoint(s.layout.boxes, s.zoom, s.inset, e.clientX - r.left, e.clientY - r.top, near);
    return at ? caretNear(s.doc, at.pageIndex, at.x, at.y, geometry()) : null;
  };

  /** What the pointer asks for, with the page under it. */
  const byPointer = (e: PointerEvent, final = false): Change => {
    const r = s.track.getBoundingClientRect();
    const at = trackToPage(s.layout.boxes, s.zoom, s.inset, e.clientX - r.left, e.clientY - r.top);
    return { source: 'pointer', originalEvent: e, ...(final ? { final } : {}), ...(at ? { pageIndex: at.pageIndex } : {}) };
  };

  /** Ask for the next place of a press or a drag, once. */
  const askDrag = (next: ViewerCaret, e: PointerEvent) => {
    if (!drag || sameCaret(drag.asked, next)) return;
    drag.asked = next;
    sel.ask(next, byPointer(e));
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

  const down = (e: PointerEvent, clicks: number): boolean => {
    const hit = hitAt(e, false);
    if (!hit) return false;
    const affinity: CaretAffinity = hit.affinity ?? 'downstream';
    if (clicks <= 1) {
      const anchor = e.shiftKey && s.caret ? s.caret.anchor : hit.offset;
      drag = { unit: 'char', base: { start: anchor, end: anchor }, x: e.clientX, y: e.clientY, dragged: false, asked: null };
      askDrag({ anchor, focus: hit.offset, affinity }, e);
    } else {
      const unit = clicks === 2 ? 'word' : 'block';
      const base = unitAt(unit, hit);
      drag = { unit, base, x: e.clientX, y: e.clientY, dragged: false, asked: null };
      askDrag({ anchor: base.start, focus: base.end, affinity: 'upstream' }, e);
    }
    return true;
  };

  const word = (e: PointerEvent): TextRange | null => {
    const hit = hitAt(e, false);
    const range = hit ? unitAt('word', hit) : null;
    return range && range.end > range.start ? range : null;
  };

  const move = (e: PointerEvent): boolean => {
    if (!drag) return false;
    if (!drag.dragged && Math.hypot(e.clientX - drag.x, e.clientY - drag.y) < 3) return false;
    const hit = hitAt(e, true);
    if (!hit) return drag.dragged;
    drag.dragged = true;
    const { base } = drag;
    if (drag.unit === 'char') {
      askDrag({ anchor: base.start, focus: hit.offset, affinity: hit.affinity ?? 'downstream' }, e);
      return true;
    }
    // By words or by paragraphs: from the far end of what the press took.
    const unit = unitAt(drag.unit, hit);
    if (unit.start < base.start) askDrag({ anchor: base.end, focus: unit.start, affinity: 'downstream' }, e);
    else askDrag({ anchor: base.start, focus: Math.max(unit.end, base.end), affinity: 'upstream' }, e);
    return true;
  };

  const up = (e: PointerEvent): boolean => {
    if (!drag) return false;
    const { dragged, asked, unit } = drag;
    drag = null;
    // The gesture ended on a selection: it was made.
    if ((dragged || unit !== 'char') && asked && asked.anchor !== asked.focus) sel.ask(asked, byPointer(e, true));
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
    schedule();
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
    const byKey = (more: Partial<Change> = {}): Change => ({ source: 'keyboard', originalEvent: e, final: true, reveal: true, ...more });
    if (!s.caret) {
      // The first key puts the caret on the page; the next ones move it.
      sel.ask(c, byKey({ final: false }));
      return true;
    }
    const range = ordered(c.anchor, c.focus);
    const collapsed = c.anchor === c.focus;
    if (asked.kind === 'all') {
      const text = s.options.geometry;
      const start = moveCaret(s.doc, s.markdown ?? '', focusOf(c), 'textStart', text);
      const end = moveCaret(s.doc, s.markdown ?? '', focusOf(c), 'textEnd', text);
      sel.ask({ anchor: start.offset, focus: end.offset, affinity: 'upstream' }, byKey({ reveal: false }));
      return true;
    }
    if (asked.kind === 'collapse') {
      if (collapsed) return false;
      sel.ask({ anchor: c.focus, focus: c.focus, affinity: c.affinity }, byKey());
      return true;
    }
    const extend = e.shiftKey;
    if (!extend && !collapsed && asked.collapses) {
      // An arrow along the line with a selection: its near end.
      const at = asked.backward ? range.start : range.end;
      sel.ask({ anchor: at, focus: at, affinity: asked.backward ? 'downstream' : 'upstream' }, byKey());
      return true;
    }
    // Any other move without Shift starts from the selection's end on
    // the side it goes to.
    const from: CaretPosition = extend || collapsed ? focusOf(c) : { offset: asked.backward ? range.start : range.end, affinity: asked.backward ? 'downstream' : 'upstream' };
    let to: CaretPosition & { goal?: number };
    if (asked.kind === 'view') to = byView({ ...c, focus: from.offset, affinity: from.affinity ?? c.affinity }, asked.backward ? -1 : 1);
    else to = moveCaret(s.doc, s.markdown ?? '', from, asked.move as CaretMove, { ...s.options.geometry, ...(asked.across ? { goal: s.caretGoal } : {}), wordStop: asked.wordStop });
    sel.ask({ anchor: extend ? c.anchor : to.offset, focus: to.offset, affinity: to.affinity ?? 'downstream' }, byKey(to.goal !== undefined ? { goal: to.goal } : {}));
    return true;
  };

  // The viewer has the focus when its root has it or, where the pages
  // take text, the input surface: not when something a layer mounted has.
  const mine = (t: EventTarget | null) => t === s.root || (!!s.input && t === s.input);
  const onFocus = (e?: FocusEvent) => {
    if (e && !mine(e.target)) return;
    s.root.classList.add('pv-focused');
    rest();
  };
  const onBlur = (e: FocusEvent) => {
    if (!mine(e.target)) return;
    s.root.classList.remove('pv-focused');
    // Not drawn without the focus: nothing to turn on and off.
    stand();
  };
  s.root.addEventListener('focusin', onFocus);
  s.root.addEventListener('focusout', onBlur);
  if (mine(own.activeElement)) onFocus();

  return {
    down,
    word,
    move,
    up,
    key,
    wants: (e) => keyMove(e, s.doc.pages[s.caretLine?.pageIndex ?? s.pageIndex]?.flow) !== null,
    destroy() {
      sel.drawing = null;
      stand();
      s.root.removeEventListener('focusin', onFocus);
      s.root.removeEventListener('focusout', onBlur);
      el.remove();
    },
  };
}
