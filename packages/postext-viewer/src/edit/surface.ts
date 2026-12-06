/**
 * The element that takes the text (#1791). One element, focusable, kept
 * at the caret; behind it an `EditContext` where the browser has one, and
 * elsewhere its own editable content. Both hold the mirror of the caret's
 * block. What either says goes through the sorter and out as edits: the
 * element's own text never changes by what the person does, only by the
 * mirror set from the document.
 */
import type { Mirror } from './mirror.js';
import type { MirrorRange, Sorter, Told } from './sort.js';

/** The part of `EditContext` used here (it is not in TypeScript's DOM
 *  library yet). */
interface EditContextLike extends EventTarget {
  readonly text: string;
  updateText(start: number, end: number, text: string): void;
  updateSelection(start: number, end: number): void;
  updateControlBounds(bounds: DOMRect): void;
  updateSelectionBounds(bounds: DOMRect): void;
  updateCharacterBounds(start: number, bounds: DOMRect[]): void;
}
interface TextUpdateLike extends Event {
  text: string;
  updateRangeStart: number;
  updateRangeEnd: number;
}

export interface SurfaceHooks {
  tell(told: Told[], e?: Event): void;
  /** The composed text changed; null when the composition is over. */
  composed(text: string | null): void;
  clipboard(e: ClipboardEvent, kind: 'copy' | 'cut'): void;
  /** The caret in the window's coordinates, for the IME's window. */
  caretRect(): DOMRect | null;
}

export interface Surface {
  element: HTMLElement;
  /** Which of the two takes the text. */
  kind: 'context' | 'element';
  /** Show the block and the selection; kept for later while a
   *  composition is under way. */
  mirror(m: Mirror): void;
  /** Say where the caret is (an `EditContext` is not on the page). */
  bounds(): void;
  /** End the composition and tell nothing more of it. */
  abort(): void;
  /** End the composition as the browser ends one that loses the focus. */
  settle(): void;
  destroy(): void;
}

type ContextWindow = Window & { EditContext?: new (init?: { text?: string }) => EditContextLike };

/** Whether the browser has an `EditContext`. */
export function hasEditContext(win: Window | null | undefined): boolean {
  return typeof (win as ContextWindow | null | undefined)?.EditContext === 'function';
}

export function createSurface(parent: HTMLElement, sorter: Sorter, hooks: SurfaceHooks, useContext: boolean): Surface {
  const own = parent.ownerDocument;
  const win = own.defaultView as ContextWindow;
  const el = own.createElement('div');
  el.className = 'pv-input';
  el.setAttribute('role', 'textbox');
  el.setAttribute('aria-multiline', 'true');
  el.tabIndex = 0;
  const context = useContext && win.EditContext ? new win.EditContext() : null;
  if (context) (el as unknown as { editContext: EditContextLike | null }).editContext = context;
  else el.contentEditable = 'true';
  parent.appendChild(el);

  let held: Mirror | null = null;
  let timer = 0;
  /** The context's text before and after what the composition holds. */
  let prefix = 0;
  let suffix = 0;

  const show = () => {
    if (!held) return;
    const { text, start, end } = held;
    if (context) {
      if (context.text !== text) context.updateText(0, context.text.length, text);
      context.updateSelection(start, end);
      return;
    }
    if (el.textContent !== text || el.childNodes.length > 1) el.textContent = text;
    // The page's selection is the element's only while it has the focus.
    if (own.activeElement !== el) return;
    const selection = own.getSelection();
    const node = el.firstChild;
    if (!selection) return;
    if (node) selection.setBaseAndExtent(node, Math.min(start, text.length), node, Math.min(end, text.length));
    else selection.collapse(el, 0);
  };

  const mirror = (m: Mirror) => {
    held = m;
    if (!sorter.composing) show();
  };

  const onKey = (e: KeyboardEvent) => {
    win.clearTimeout(timer);
    const { told, handled, expect } = sorter.key(e);
    if (handled) e.preventDefault();
    hooks.tell(told, e);
    // Once the key's task is over: the input it stood for when none came,
    // and nothing held of it for an input that comes by another way.
    if (expect || handled) timer = win.setTimeout(() => hooks.tell(sorter.expired()), 0);
  };

  const onBeforeInput = (e: InputEvent) => {
    const type = e.inputType;
    // A composition changes the element's text itself; the rest is told
    // and the text stays as the document has it.
    if (e.cancelable && !sorter.composing && !type.includes('Composition')) e.preventDefault();
    let target: MirrorRange | null = null;
    if (type === 'insertReplacementText' && !context) {
      const r = e.getTargetRanges()[0];
      if (r && r.startContainer === el.firstChild && r.endContainer === el.firstChild) target = { start: r.startOffset, end: r.endOffset };
    }
    hooks.tell(sorter.beforeInput({ inputType: type, data: e.data, dataTransfer: e.dataTransfer, target }), e);
  };

  const onPaste = (e: ClipboardEvent) => {
    e.preventDefault();
    hooks.tell(sorter.beforeInput({ inputType: 'insertFromPaste', dataTransfer: e.clipboardData }), e);
  };
  const onCopy = (e: ClipboardEvent) => hooks.clipboard(e, 'copy');
  const onCut = (e: ClipboardEvent) => hooks.clipboard(e, 'cut');

  const onStart = (e: Event) => {
    prefix = held?.start ?? 0;
    suffix = held ? held.text.length - held.end : 0;
    hooks.tell(sorter.compositionStart(), e);
    hooks.composed('');
  };
  const update = (text: string, e: Event) => {
    const told = sorter.compositionUpdate(text);
    hooks.composed(text);
    hooks.tell(told, e);
  };
  const onEnd = (e: Event) => {
    const data = (e as CompositionEvent).data;
    const told = sorter.compositionEnd(data ?? '');
    hooks.composed(null);
    hooks.tell(told, e);
    // The element's text is the document's again.
    show();
  };
  const onUpdate = (e: Event) => update((e as CompositionEvent).data ?? '', e);

  const onTextUpdate = (e: Event) => {
    if (!context) return;
    const u = e as TextUpdateLike;
    if (sorter.composing) {
      update(context.text.slice(prefix, Math.max(prefix, context.text.length - suffix)), e);
      return;
    }
    const whole = !held || (u.updateRangeStart === held.start && u.updateRangeEnd === held.end);
    const told = sorter.inserted(u.text, whole ? null : { start: u.updateRangeStart, end: u.updateRangeEnd });
    // What arrived is in the context's text, and not in the document yet.
    show();
    hooks.tell(told, e);
  };
  const onCharacterBounds = (e: Event) => {
    const r = hooks.caretRect();
    const { rangeStart, rangeEnd } = e as Event & { rangeStart: number; rangeEnd: number };
    if (r && context) context.updateCharacterBounds(rangeStart, Array.from({ length: Math.max(0, rangeEnd - rangeStart) }, () => r));
  };
  const onFocus = () => show();

  el.addEventListener('keydown', onKey);
  el.addEventListener('beforeinput', onBeforeInput);
  el.addEventListener('paste', onPaste);
  el.addEventListener('copy', onCopy);
  el.addEventListener('cut', onCut);
  el.addEventListener('focus', onFocus);
  const composer: EventTarget = context ?? el;
  composer.addEventListener('compositionstart', onStart);
  composer.addEventListener('compositionend', onEnd);
  if (context) {
    context.addEventListener('textupdate', onTextUpdate);
    context.addEventListener('characterboundsupdate', onCharacterBounds);
  } else el.addEventListener('compositionupdate', onUpdate);

  const refocus = () => {
    if (own.activeElement !== el) return;
    el.blur();
    el.focus({ preventScroll: true });
  };

  return {
    element: el,
    kind: context ? 'context' : 'element',
    mirror,
    bounds() {
      if (!context) return;
      const r = hooks.caretRect();
      if (!r) return;
      context.updateControlBounds(el.getBoundingClientRect());
      context.updateSelectionBounds(r);
    },
    abort() {
      const was = sorter.composing;
      sorter.drop();
      if (!was) return;
      refocus();
      hooks.composed(null);
      show();
    },
    settle() {
      if (sorter.composing) refocus();
    },
    destroy() {
      win.clearTimeout(timer);
      el.remove();
    },
  };
}
