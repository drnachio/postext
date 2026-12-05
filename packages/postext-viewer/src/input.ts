/**
 * Pointer and keyboard: drag to select, double click for a word, clicks
 * and hovers with what is under the point, page keys, copy.
 */
import { caretAt, wordAt, type TextRange } from 'postext';
import { annotationAt } from 'postext/annotate';
import type { ViewerState } from './state.js';
import type { ViewerPointerEvent } from './types.js';
import { trackToPage } from './layout.js';
import { ordered, selectedText, stepOffset } from './selection.js';
import type { CaretControl } from './caret.js';

export interface InputHooks {
  setSelection(range: TextRange | null, final: boolean): void;
  goToPage(i: number): void;
  zoomBy(factor: number): void;
  /** The caret, when the viewer has one (`caret: true`): the presses and
   *  the keys are its own first. */
  caret: CaretControl | null;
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
  return {
    pageIndex: at.pageIndex,
    x: at.x,
    y: at.y,
    ...(hit ? { offset: hit.offset, blockId: hit.blockId, ...(hit.chapter !== undefined ? { chapter: hit.chapter } : {}) } : {}),
    annotations: annotationAt([...(s.shapes.get(at.pageIndex) ?? [])], at.pageIndex, at.x, at.y),
    originalEvent: e,
  };
}

/** Wire the input; returns the clean-up. */
export function attachInput(s: ViewerState, hooks: InputHooks): () => void {
  let anchor: number | null = null;
  let dragged = false;
  let down: PointerEvent | null = null;
  let hoverKey = '';
  /** Ignore the click a selecting drag ends with. */
  let swallowClick = false;
  /** A press the caret took. */
  let caretDown = false;

  const ownOffset = (p: ViewerPointerEvent | null) =>
    p?.offset !== undefined && (p.chapter === undefined || p.chapter === s.options.geometry?.ownChapter) ? p.offset : null;

  const onDown = (e: PointerEvent) => {
    if (e.button !== 0 || s.options.selectable === false || e.pointerType === 'touch') return;
    if (hooks.caret) {
      if (!hooks.caret.down(e)) return;
      caretDown = true;
      s.track.setPointerCapture?.(e.pointerId);
      s.root.focus({ preventScroll: true });
      return;
    }
    const p = pointerInfo(s, e);
    const offset = ownOffset(p);
    if (offset === null) return;
    if (e.shiftKey && s.selection) {
      const keep = Math.abs(offset - s.selection.start) > Math.abs(offset - s.selection.end) ? s.selection.start : s.selection.end;
      anchor = keep;
      hooks.setSelection(ordered(keep, offset), false);
    } else {
      anchor = offset;
    }
    dragged = false;
    down = e;
    s.track.setPointerCapture?.(e.pointerId);
    s.root.focus({ preventScroll: true });
  };

  const onMove = (e: PointerEvent) => {
    if (caretDown) {
      hooks.caret?.move(e);
      return;
    }
    if (anchor !== null && down) {
      if (!dragged && Math.hypot(e.clientX - down.clientX, e.clientY - down.clientY) < 3) return;
      dragged = true;
      const offset = ownOffset(pointerInfo(s, e));
      if (offset !== null) hooks.setSelection(anchor === offset ? null : ordered(anchor, offset), false);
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
      s.track.releasePointerCapture?.(e.pointerId);
      if (hooks.caret?.up()) swallowClick = true;
      return;
    }
    if (anchor === null) return;
    s.track.releasePointerCapture?.(e.pointerId);
    if (dragged && s.selection) {
      hooks.setSelection(s.selection, true);
      swallowClick = true;
    }
    anchor = null;
    down = null;
  };

  const onClick = (e: MouseEvent) => {
    if (swallowClick) {
      swallowClick = false;
      return;
    }
    const p = pointerInfo(s, e);
    if (!p) return;
    if (!hooks.caret && !e.shiftKey && e.detail < 2 && s.selection) hooks.setSelection(null, true);
    s.emit('click', p);
    const top = p.annotations[0];
    const a = top !== undefined ? s.annotations.find((x) => x.id === top) : undefined;
    if (a) s.emit('annotationclick', { id: a.id, annotation: a, pageIndex: p.pageIndex, originalEvent: e });
  };

  const onDouble = (e: MouseEvent) => {
    if (hooks.caret || s.options.selectable === false || !s.markdown) return;
    const at = clientToPage(s, e.clientX, e.clientY);
    if (!at) return;
    const word = wordAt(s.doc, at.pageIndex, at.x, at.y, s.markdown, s.options.geometry);
    if (word && (word.chapter === undefined || word.chapter === s.options.geometry?.ownChapter)) hooks.setSelection({ start: word.start, end: word.end }, true);
  };

  const onKey = (e: KeyboardEvent) => {
    if (e.target !== s.root) return;
    if (hooks.caret?.key(e)) {
      e.preventDefault();
      return;
    }
    const n = s.doc.pages.length;
    switch (e.key) {
      case 'PageDown': hooks.goToPage(Math.min(n - 1, s.pageIndex + 1)); break;
      case 'PageUp': hooks.goToPage(Math.max(0, s.pageIndex - 1)); break;
      case 'Home': hooks.goToPage(0); break;
      case 'End': hooks.goToPage(n - 1); break;
      case 'Escape':
        if (!s.selection) return;
        hooks.setSelection(null, true);
        break;
      case '+': case '=':
        if (!(e.ctrlKey || e.metaKey)) return;
        hooks.zoomBy(1.25);
        break;
      case '-':
        if (!(e.ctrlKey || e.metaKey)) return;
        hooks.zoomBy(0.8);
        break;
      case 'ArrowLeft': case 'ArrowRight': {
        // Shift + arrow moves the selection's end a character.
        if (!e.shiftKey || !s.selection || !s.markdown) return;
        const end = stepOffset(s.markdown, s.selection.end, e.key === 'ArrowRight' ? 1 : -1);
        hooks.setSelection(end <= s.selection.start ? null : { start: s.selection.start, end }, true);
        break;
      }
      default: return;
    }
    e.preventDefault();
  };

  const onCopy = (e: ClipboardEvent) => {
    if (!s.selection || !s.markdown || !e.clipboardData) return;
    const text = s.options.copyText ? s.options.copyText(s.selection, s.markdown) : selectedText(s.markdown, s.selection);
    e.clipboardData.setData('text/plain', text);
    e.preventDefault();
  };

  const onLeave = () => {
    hoverKey = '';
    s.track.style.cursor = '';
  };

  s.track.addEventListener('pointerdown', onDown);
  s.track.addEventListener('pointermove', onMove);
  s.track.addEventListener('pointerup', onUp);
  s.track.addEventListener('pointercancel', onUp);
  s.track.addEventListener('pointerleave', onLeave);
  s.track.addEventListener('click', onClick);
  s.track.addEventListener('dblclick', onDouble);
  s.root.addEventListener('keydown', onKey);
  s.root.addEventListener('copy', onCopy);
  return () => {
    s.track.removeEventListener('pointerdown', onDown);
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
