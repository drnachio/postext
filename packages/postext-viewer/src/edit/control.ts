/**
 * Writing on the page (#1791): the input surface kept at the caret, and
 * what it hears told to the host as `edit` events with the range of the
 * Markdown each one replaces. The viewer changes no text: the host
 * applies the edit and gives the next document.
 */
import { moveCaret, type TextRange, type TextRect } from 'postext';
import type { ViewerState } from '../state.js';
import type { ViewerCaret, ViewerSource } from '../types.js';
import { caretBox, isMac } from '../caretKeys.js';
import { paintMarks } from '../pages.js';
import { rectsOf } from '../relayout.js';
import { ordered, selectedText } from '../selection.js';
import type { ViewerEditEvent } from './types.js';
import { mirrorOf, mirrorRange, plainReading, type Mirror } from './mirror.js';
import { createSorter, deleteMoves, type Told } from './sort.js';
import { createSurface, hasEditContext, type Surface } from './surface.js';

export interface EditControl {
  element: HTMLElement;
  surface: Surface['kind'];
  /** The host's selection while its text is ahead of the pages; with
   *  null the pages have caught up, and what waited is done. */
  setPending(selection: ViewerCaret | null): void;
  /** The host's text is ahead of the pages, or something waits for them:
   *  what the person does next waits behind it (`defer`). */
  readonly waiting: boolean;
  /** Keep a move of the caret for when the pages have caught up. */
  defer(run: () => void): void;
  /** The caret was placed: by the host (`'api'`), by the person, or by
   *  the pages moving under it. */
  placed(source: ViewerSource | 'layout'): void;
  /** A press on the pages: a composition under way ends first. */
  settle(): void;
  destroy(): void;
}

/** A clipboard's data read while its event lasts, for an edit told later. */
function kept(data: DataTransfer): Pick<DataTransfer, 'getData'> {
  const held = new Map(['text/plain', 'text/markdown', 'text/html'].map((type) => [type, data.getData(type)]));
  return { getData: (type) => held.get(type) ?? '' };
}

export function createEditing(s: ViewerState): EditControl {
  const own = s.root.ownerDocument;
  const mac = isMac();
  const sorter = createSorter({ mac, mode: () => s.options.composition ?? 'steps' });
  let pending: ViewerCaret | null = null;
  const queue: (() => void)[] = [];
  /** The Markdown the composition has put so far. */
  let comp: TextRange | null = null;
  let mirror: Mirror | null = null;
  let boundsAsked = false;

  const preview = own.createElement('div');
  preview.className = 'pv-composition';
  preview.setAttribute('aria-hidden', 'true');

  const caretRect = (): DOMRect | null => {
    const box = s.caretLine ? caretBox(s.layout.boxes, s.zoom, s.inset, s.caretLine) : null;
    if (!box) return null;
    const r = s.track.getBoundingClientRect();
    return new DOMRect(r.left + box.left, r.top + box.top, Math.max(1, box.right - box.left), Math.max(1, box.bottom - box.top));
  };

  const surface = createSurface(s.track, sorter, { tell, composed, clipboard, caretRect }, s.options.inputSurface !== 'element' && hasEditContext(own.defaultView));
  const el = surface.element;
  s.input = el;

  /** The line under the text a composition has put (`'steps'`). */
  function underline(range: TextRange | null): void {
    const before = s.composingRects;
    const next: Map<number, TextRect[]> = range && range.end > range.start ? rectsOf(s, range) : new Map();
    if (!before.size && !next.size) return;
    s.composingRects = next;
    for (const i of new Set([...before.keys(), ...next.keys()])) paintMarks(s, i);
  }

  /** The composed text drawn at the caret (`'commit'`): the pages are
   *  not laid out again until it is committed. */
  function composed(text: string | null): void {
    const draw = text !== null && text !== '' && (s.options.composition ?? 'steps') === 'commit';
    const line = s.caretLine;
    const view = line ? s.views[line.pageIndex] : undefined;
    s.root.classList.toggle('pv-composing', draw);
    if (!draw || !line || !view) {
      preview.remove();
      return;
    }
    const vertical = s.doc.pages[line.pageIndex]?.flow?.writingMode === 'vertical-rl';
    const length = Math.hypot(line.to.x - line.from.x, line.to.y - line.from.y);
    preview.textContent = text;
    preview.style.font = mirror?.font ?? '';
    preview.style.writingMode = vertical ? 'vertical-rl' : '';
    preview.style[vertical ? 'width' : 'height'] = `${length}px`;
    preview.style[vertical ? 'height' : 'width'] = '';
    preview.style.lineHeight = `${length}px`;
    preview.style.left = `${(Math.min(line.from.x, line.to.x) - s.inset) * s.zoom}px`;
    preview.style.top = `${(Math.min(line.from.y, line.to.y) - s.inset) * s.zoom}px`;
    preview.style.transform = `${vertical ? 'translateX(-100%) ' : ''}scale(${s.zoom})`;
    if (preview.parentNode !== view.element) view.element.appendChild(preview);
  }

  /** Tell one edit; true when the host refused it. */
  function emit(t: Told, e?: Event, data?: Pick<DataTransfer, 'getData'> | null): boolean {
    const c = pending ?? s.caret;
    if (!c) return false;
    let range = ordered(c.anchor, c.focus);
    if (t.replaces === 'composition') range = comp ?? range;
    else if (typeof t.replaces === 'object') range = pending || !mirror ? range : mirrorRange(mirror, t.replaces);
    else if (range.start === range.end && !pending) {
      // Nothing selected: a delete takes its unit from the caret, as the
      // page has it.
      for (const move of deleteMoves(t.inputType)) {
        const to = moveCaret(s.doc, s.markdown ?? '', { offset: c.focus, affinity: c.affinity }, move, { ...s.options.geometry, wordStop: mac ? 'end' : 'start' }).offset;
        range = { start: Math.min(range.start, to), end: Math.max(range.end, to) };
      }
    }
    if (range.start === range.end && (t.inputType === 'deleteByCut' || t.inputType === 'deleteContent' || t.inputType === 'deleteByDrag')) return false;
    // The first state of a composition takes the selection's place; the
    // ones after it, what the one before put.
    if (t.composing && t.replaces === 'selection') comp = { ...range };
    let refused = false;
    const transfer = data ?? t.dataTransfer;
    const event: ViewerEditEvent = {
      inputType: t.inputType,
      range,
      ...(t.text !== undefined ? { text: t.text } : {}),
      ...(transfer ? { dataTransfer: transfer as DataTransfer } : {}),
      composing: t.composing,
      selection: c,
      pending: pending !== null,
      ...(e ? { originalEvent: e } : {}),
      preventDefault() {
        refused = true;
      },
      get defaultPrevented() {
        return refused;
      },
    };
    s.emit('edit', event);
    if (!t.composing) {
      comp = null;
      underline(null);
    } else if (refused) {
      comp = null;
      underline(null);
      surface.abort();
    }
    return refused;
  }

  /** Tell edits; true when the host refused one. */
  function tell(told: Told[], e?: Event): boolean {
    let refused = false;
    for (const t of told) {
      if (!queue.length) {
        if (emit(t, e)) refused = true;
        continue;
      }
      // Behind what waits for the pages, in the order it was done.
      const data = t.dataTransfer ? kept(t.dataTransfer) : null;
      queue.push(() => emit(t, e, data));
    }
    return refused;
  }

  function clipboard(e: ClipboardEvent, kind: 'copy' | 'cut'): void {
    const range = s.selection;
    if (!range || s.markdown === undefined || !e.clipboardData) return;
    e.preventDefault();
    // Read before the host hears of a cut: its answer may be the next
    // document.
    const markdown = selectedText(s.markdown, range);
    const plain = s.options.copyText ? s.options.copyText(range, s.markdown) : plainReading(s.doc, s.markdown, range, s.options.geometry?.ownChapter);
    const data = e.clipboardData;
    if (kind === 'cut' && tell([{ inputType: 'deleteByCut', composing: false, replaces: 'selection' }], e)) return;
    data.setData('text/plain', plain);
    data.setData('text/markdown', markdown);
  }

  const frame = (run: () => void) => (own.defaultView ?? globalThis).requestAnimationFrame(run);
  let label = '';

  function refresh(): void {
    const box = s.caretLine ? caretBox(s.layout.boxes, s.zoom, s.inset, s.caretLine) : null;
    // Without a caret: at the corner of the view, so that the focus
    // scrolls nothing.
    const left = box ? box.left : s.scroller.scrollLeft;
    const top = box ? box.top : s.scroller.scrollTop;
    const height = box ? Math.max(8, box.bottom - box.top) : 16;
    el.style.left = `${left}px`;
    el.style.top = `${top}px`;
    el.style.height = `${height}px`;
    el.style.fontSize = `${Math.max(8, height * 0.8)}px`;
    const name = s.labels.input ?? s.labels.viewer;
    if (name !== label) el.setAttribute('aria-label', (label = name));
    if (!sorter.composing) {
      mirror = mirrorOf(s.doc, s.markdown, s.caret, s.options.geometry?.ownChapter);
      surface.mirror(mirror);
    }
    if (boundsAsked) return;
    boundsAsked = true;
    frame(() => {
      boundsAsked = false;
      if (!s.destroyed && own.activeElement === el) surface.bounds();
    });
  }

  const drain = () => {
    while (queue.length && !pending) queue.shift()!();
  };

  const onRootFocus = () => el.focus({ preventScroll: true });
  const onScroll = () => {
    if (boundsAsked || own.activeElement !== el) return;
    boundsAsked = true;
    frame(() => {
      boundsAsked = false;
      if (!s.destroyed) surface.bounds();
    });
  };
  s.root.addEventListener('focus', onRootFocus);
  s.scroller.addEventListener('scroll', onScroll, { passive: true });
  if (own.activeElement === s.root) onRootFocus();
  refresh();

  return {
    element: el,
    surface: surface.kind,
    setPending(selection) {
      pending = selection;
      // The host answered a state of the composition: what it put ends
      // where it left the caret.
      const at = selection ?? s.caret;
      if (comp && sorter.composing && at) comp = { start: comp.start, end: Math.max(comp.start, at.focus) };
      if (selection) return;
      if (comp && sorter.composing) underline(comp);
      drain();
    },
    get waiting() {
      return pending !== null || queue.length > 0;
    },
    defer(run) {
      queue.push(run);
    },
    placed(source) {
      if (source === 'api' && comp && sorter.composing && s.caret && !pending) {
        comp = { start: comp.start, end: Math.max(comp.start, s.caret.focus) };
      }
      // While the host's text is ahead, the range is not one of the pages'.
      if (comp && sorter.composing && !pending) underline(comp);
      refresh();
      if (sorter.composing) composed(sorter.composed);
    },
    settle() {
      surface.settle();
    },
    destroy() {
      s.input = null;
      s.root.removeEventListener('focus', onRootFocus);
      s.scroller.removeEventListener('scroll', onScroll);
      s.root.classList.remove('pv-composing');
      underline(null);
      preview.remove();
      const focused = own.activeElement === el;
      surface.destroy();
      if (focused) s.root.focus({ preventScroll: true });
    },
  };
}
