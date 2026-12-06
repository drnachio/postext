/**
 * Pointer and keyboard: drag to select, double click for a word, clicks
 * and hovers with what is under the point, page keys, copy.
 */
import { caretAt, caretNear, wordAt, type CaretHit } from 'postext';
import { annotationAt } from 'postext/annotate';
import type { ViewerState } from './state.js';
import type { ViewerCancelable, ViewerCaret, ViewerPointerEvent } from './types.js';
import { pageByRow, trackToPage } from './layout.js';
import { sameCaret, selectedText, stepOffset } from './selection.js';
import type { CaretControl } from './caret.js';
import type { Change, SelectionControl } from './select.js';
import type { EditControl } from './edit/control.js';

export interface InputHooks {
  sel: SelectionControl;
  goToPage(i: number): void;
  /** `about`: the point of the view (CSS px from its corner) the zoom
   *  keeps in place. */
  zoomBy(factor: number, source: 'keyboard' | 'wheel', about?: { x: number; y: number }): void;
  /** The caret, when the viewer draws one (`caret: true`): the presses
   *  and the keys are its own first. */
  caret: CaretControl | null;
  /** The input surface, when the pages take text (`editable`). */
  edit: EditControl | null;
}

/** A viewport point on a page, in sheet px. */
export function clientToPage(s: ViewerState, clientX: number, clientY: number) {
  const r = s.track.getBoundingClientRect();
  return trackToPage(s.layout.boxes, s.zoom, s.inset, clientX - r.left, clientY - r.top);
}

function pointerInfo(s: ViewerState, e: MouseEvent): ViewerPointerEvent | null {
  const at = clientToPage(s, e.clientX, e.clientY);
  if (!at) return null;
  const hit = caretAt(s.doc, at.pageIndex, at.x, at.y, s.options.geometry);
  const info: ViewerPointerEvent = {
    pageIndex: at.pageIndex,
    x: at.x,
    y: at.y,
    ...(hit ? { offset: hit.offset, blockId: hit.blockId, ...(hit.chapter !== undefined ? { chapter: hit.chapter } : {}) } : {}),
    annotations: annotationAt([...(s.shapes.get(at.pageIndex) ?? [])], at.pageIndex, at.x, at.y),
    originalEvent: e,
  };
  // The nearest place in text is looked for when a listener reads it.
  let near: CaretHit | null | undefined;
  const nearest = () => (near === undefined ? (near = caretNear(s.doc, at.pageIndex, at.x, at.y, { ...s.options.geometry, ...(s.markdown !== undefined ? { markdown: s.markdown } : {}) })) : near);
  Object.defineProperty(info, 'nearestOffset', { enumerable: true, get: () => nearest()?.offset });
  Object.defineProperty(info, 'nearestAffinity', { enumerable: true, get: () => nearest()?.affinity });
  return info;
}

/** The event with a `preventDefault` of its own. */
function cancelable<T extends object>(event: T): T & ViewerCancelable {
  let refused = false;
  Object.defineProperty(event, 'preventDefault', { value: () => { refused = true; } });
  Object.defineProperty(event, 'defaultPrevented', { enumerable: true, get: () => refused });
  return event as T & ViewerCancelable;
}

/** Wire the input; returns the clean-up. */
export function attachInput(s: ViewerState, hooks: InputHooks): () => void {
  const { sel } = hooks;
  /** A press on text in a viewer without a drawn caret: where it started,
   *  and what was last asked for. */
  let drag: { anchor: number; x: number; y: number; dragged: boolean; extended: boolean; asked: ViewerCaret | null } | null = null;
  /** Where the last press was, for the click's distance, and its place
   *  in a run of presses. */
  let press = { time: 0, x: 0, y: 0, clicks: 0 };
  /** The host took the press (`pointerdown` refused): the click that ends
   *  it changes nothing. */
  let refused = false;
  let captured = false;
  let hoverKey = '';
  /** Ignore the click a selecting drag ends with. */
  let swallowClick = false;
  /** A press the caret took. */
  let caretDown = false;

  const ownOffset = (p: ViewerPointerEvent | null) =>
    p?.offset !== undefined && (p.chapter === undefined || p.chapter === s.options.geometry?.ownChapter) ? p.offset : null;

  /** Whether the event is inside what a layer mounted, and so the
   *  layer's own. */
  const inMount = (e: Event): boolean => {
    const target = e.target as Element | null;
    const host = target?.closest?.('.pv-host') as HTMLElement | null | undefined;
    if (!host || host === target) return false;
    return !s.layers.find((l) => l.id === host.dataset.layer)?.passPointer;
  };

  const byPointer = (e: MouseEvent, pageIndex: number | undefined, final = false): Change =>
    ({ source: 'pointer', originalEvent: e, ...(final ? { final } : {}), ...(pageIndex !== undefined ? { pageIndex } : {}) });

  /** The pointer is the viewer's from the moment a drag starts. */
  const capture = (e: PointerEvent) => {
    if (captured) return;
    captured = true;
    s.track.setPointerCapture?.(e.pointerId);
  };
  const release = (e: PointerEvent) => {
    if (!captured) return;
    captured = false;
    s.track.releasePointerCapture?.(e.pointerId);
  };

  const onDown = (e: PointerEvent) => {
    refused = false;
    swallowClick = false;
    drag = null;
    if (inMount(e)) return;
    // A composition under way ends where it is before the caret moves.
    hooks.edit?.settle();
    const again = e.button === 0 && e.timeStamp - press.time < 500 && Math.hypot(e.clientX - press.x, e.clientY - press.y) < 5;
    press = { time: e.timeStamp, x: e.clientX, y: e.clientY, clicks: again ? (press.clicks % 3) + 1 : 1 };
    const p = pointerInfo(s, e);
    if (p) {
      const event = cancelable(Object.assign(p, { clicks: press.clicks }));
      s.emit('pointerdown', event);
      refused = event.defaultPrevented;
    }
    if (refused || e.button !== 0 || s.options.selectable === false || e.pointerType === 'touch') return;
    if (hooks.caret) {
      if (p && press.clicks === 2) {
        // The word is taken at this press: the host hears of it first.
        const event = cancelable(Object.assign(pointerInfo(s, e)!, { clicks: 2, range: hooks.caret.word(e) }));
        s.emit('dblclick', event);
        if (event.defaultPrevented) {
          refused = true;
          return;
        }
      }
      if (!hooks.caret.down(e, press.clicks)) return;
      caretDown = true;
      (s.input ?? s.root).focus({ preventScroll: true });
      return;
    }
    const offset = ownOffset(p);
    if (offset === null || !p) return;
    // Shift extends from the anchor held, whoever set it.
    const from = e.shiftKey && s.caret ? s.caret.anchor : null;
    drag = { anchor: from ?? offset, x: e.clientX, y: e.clientY, dragged: false, extended: from !== null, asked: null };
    if (from !== null) askDrag(offset, e, p.pageIndex);
    (s.input ?? s.root).focus({ preventScroll: true });
  };

  const askDrag = (offset: number, e: PointerEvent, pageIndex: number) => {
    if (!drag) return;
    const next: ViewerCaret = { anchor: drag.anchor, focus: offset, affinity: offset >= drag.anchor ? 'upstream' : 'downstream' };
    if (sameCaret(drag.asked, next)) return;
    drag.asked = next;
    sel.ask(next, byPointer(e, pageIndex));
  };

  const onMove = (e: PointerEvent) => {
    if (caretDown) {
      if (hooks.caret?.move(e)) capture(e);
      return;
    }
    if (drag) {
      if (!drag.dragged && Math.hypot(e.clientX - drag.x, e.clientY - drag.y) < 3) return;
      drag.dragged = true;
      capture(e);
      const p = pointerInfo(s, e);
      const offset = ownOffset(p);
      if (offset !== null && p) askDrag(offset, e, p.pageIndex);
      return;
    }
    if (inMount(e)) {
      onLeave();
      return;
    }
    const p = pointerInfo(s, e);
    const key = p ? `${p.pageIndex}|${p.blockId ?? ''}|${p.annotations.join(',')}` : '';
    s.track.style.cursor = p?.annotations.length ? 'pointer' : p?.blockId && s.options.selectable !== false ? 'text' : '';
    if (key === hoverKey) return;
    hoverKey = key;
    if (p) s.emit('hover', p);
  };

  const onUp = (e: PointerEvent) => {
    if (caretDown) {
      caretDown = false;
      release(e);
      if (hooks.caret?.up(e)) swallowClick = true;
      return;
    }
    if (!drag) return;
    release(e);
    const { dragged, extended, asked } = drag;
    drag = null;
    if (!asked || !(dragged || extended)) return;
    // The gesture ended: what it asked for last was made.
    sel.ask(asked, byPointer(e, clientToPage(s, e.clientX, e.clientY)?.pageIndex, true));
    if (dragged && asked.anchor !== asked.focus) swallowClick = true;
  };

  const onClick = (e: MouseEvent) => {
    if (inMount(e)) return;
    if (swallowClick) {
      swallowClick = false;
      return;
    }
    // A press dragged away and released elsewhere is no click.
    if (e.detail > 0 && Math.hypot(e.clientX - press.x, e.clientY - press.y) > (s.options.clickDistance ?? 4)) return;
    const p = pointerInfo(s, e);
    if (!p) return;
    if (!refused && !hooks.caret && !e.shiftKey && e.detail < 2) {
      // A plain click: nothing selected, and the place held for a Shift +
      // press to extend from.
      const offset = ownOffset(p);
      const next: ViewerCaret | null = offset !== null ? { anchor: offset, focus: offset, affinity: 'downstream' } : null;
      if (s.selection || !sameCaret(next, s.caret)) sel.ask(next, byPointer(e, p.pageIndex, true));
    }
    s.emit('click', p);
    const top = p.annotations[0];
    const a = top !== undefined ? s.annotations.find((x) => x.id === top) : undefined;
    if (a) s.emit('annotationclick', { id: a.id, annotation: a, pageIndex: p.pageIndex, originalEvent: e });
  };

  const onDouble = (e: MouseEvent) => {
    // With a drawn caret the word was taken, and told, at the second press.
    if (hooks.caret || inMount(e)) return;
    const p = pointerInfo(s, e);
    if (!p) return;
    const found = s.markdown ? wordAt(s.doc, p.pageIndex, p.x, p.y, s.markdown, s.options.geometry) : null;
    const word = found && (found.chapter === undefined || found.chapter === s.options.geometry?.ownChapter) ? { start: found.start, end: found.end } : null;
    const event = cancelable(Object.assign(p, { clicks: 2, range: word }));
    s.emit('dblclick', event);
    if (event.defaultPrevented || refused || !word || s.options.selectable === false) return;
    sel.ask({ anchor: word.start, focus: word.end, affinity: 'upstream' }, byPointer(e, p.pageIndex, true));
  };

  const onKey = (e: KeyboardEvent) => {
    if (e.target !== s.root && e.target !== s.input) return;
    // The keys of a composition are the IME's.
    if (e.target === s.input && (e.isComposing || e.keyCode === 229)) return;
    // The host's text is ahead of the pages: a move of the caret waits
    // for the pages it moves on.
    if (hooks.edit?.waiting && hooks.caret?.wants(e)) {
      hooks.edit.defer(() => hooks.caret?.key(e));
      e.preventDefault();
      return;
    }
    if (hooks.caret?.key(e)) {
      e.preventDefault();
      return;
    }
    const n = s.doc.pages.length;
    switch (e.key) {
      // By a page; by an opening when the pages face each other.
      case 'PageDown': hooks.goToPage(pageByRow(s.layout.boxes, s.pageIndex, 1)); break;
      case 'PageUp': hooks.goToPage(pageByRow(s.layout.boxes, s.pageIndex, -1)); break;
      case 'Home': hooks.goToPage(0); break;
      case 'End': hooks.goToPage(n - 1); break;
      case 'Escape':
        if (!s.selection || !s.caret) return;
        sel.ask({ ...s.caret, anchor: s.caret.focus }, { source: 'keyboard', final: true, originalEvent: e });
        break;
      case '+': case '=':
        if (!(e.ctrlKey || e.metaKey) || s.options.zoomKeys === false) return;
        hooks.zoomBy(1.25, 'keyboard');
        break;
      case '-':
        if (!(e.ctrlKey || e.metaKey) || s.options.zoomKeys === false) return;
        hooks.zoomBy(0.8, 'keyboard');
        break;
      case 'ArrowLeft': case 'ArrowRight': {
        // Shift + arrow moves the selection's end a character.
        if (!e.shiftKey || !s.selection || !s.markdown) return;
        const { start } = s.selection;
        const end = Math.max(start, stepOffset(s.markdown, s.selection.end, e.key === 'ArrowRight' ? 1 : -1));
        sel.ask({ anchor: start, focus: end, affinity: 'upstream' }, { source: 'keyboard', final: true, originalEvent: e });
        break;
      }
      default: return;
    }
    e.preventDefault();
  };

  const onCopy = (e: ClipboardEvent) => {
    // The input surface answered it already (`editable`).
    if (e.defaultPrevented || !s.selection || !s.markdown || !e.clipboardData) return;
    const text = s.options.copyText ? s.options.copyText(s.selection, s.markdown) : selectedText(s.markdown, s.selection);
    e.clipboardData.setData('text/plain', text);
    e.preventDefault();
  };

  /** Ctrl or Cmd with the wheel, which is also what a pinch on a
   *  trackpad sends: the pages zoom about the pointer (`zoomWheel`). */
  const onWheel = (e: WheelEvent) => {
    if (!s.options.zoomWheel || !(e.ctrlKey || e.metaKey)) return;
    e.preventDefault();
    const delta = e.deltaY * (e.deltaMode === 1 ? 16 : e.deltaMode === 2 ? s.scroller.clientHeight : 1);
    const factor = Math.min(2, Math.max(0.5, Math.exp(-delta * 0.01)));
    const r = s.scroller.getBoundingClientRect();
    hooks.zoomBy(factor, 'wheel', { x: e.clientX - r.left, y: e.clientY - r.top });
  };

  const onLeave = () => {
    hoverKey = '';
    s.track.style.cursor = '';
  };

  /** Where the pages take text a press leaves the focus in the input
   *  surface: the browser would move it to the scroller and back, and an
   *  IME's window and a phone's keyboard would close in between. */
  const onMouseDown = (e: MouseEvent) => {
    if (!s.input || inMount(e)) return;
    e.preventDefault();
    s.input.focus({ preventScroll: true });
  };

  s.track.addEventListener('pointerdown', onDown);
  s.track.addEventListener('mousedown', onMouseDown);
  s.track.addEventListener('pointermove', onMove);
  s.track.addEventListener('pointerup', onUp);
  s.track.addEventListener('pointercancel', onUp);
  s.track.addEventListener('pointerleave', onLeave);
  s.track.addEventListener('click', onClick);
  s.track.addEventListener('dblclick', onDouble);
  s.root.addEventListener('keydown', onKey);
  s.root.addEventListener('copy', onCopy);
  s.scroller.addEventListener('wheel', onWheel, { passive: false });
  return () => {
    s.scroller.removeEventListener('wheel', onWheel);
    s.track.removeEventListener('pointerdown', onDown);
    s.track.removeEventListener('mousedown', onMouseDown);
    s.track.removeEventListener('pointermove', onMove);
    s.track.removeEventListener('pointerup', onUp);
    s.track.removeEventListener('pointercancel', onUp);
    s.track.removeEventListener('pointerleave', onLeave);
    s.track.removeEventListener('click', onClick);
    s.track.removeEventListener('dblclick', onDouble);
    s.root.removeEventListener('keydown', onKey);
    s.root.removeEventListener('copy', onCopy);
  };
}
