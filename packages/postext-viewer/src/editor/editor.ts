/**
 * `createPageEditor` (#1791): writing on the page for a host that keeps
 * Markdown. The viewer says what the person did (`edit`), `applyEdit`
 * writes it into the Markdown, a layout worker sets the new text from the
 * page before the edit, and the viewer shows it with the caret where the
 * edit left it. The text is always the editor's: the pages follow it, an
 * edit or two behind while a layout is on its way.
 *
 * A key that leaves its paragraph on the same lines does not wait for
 * that layout (#1792): the paragraph is laid out here (`createLayoutAhead`)
 * and shown in the key's own task, and the layout that follows confirms it.
 */
import { createLayoutAhead, type LayoutAhead, type LayoutAheadPaint, type PostextConfig, type PostextContent, type Resource, type VDTDocument } from 'postext';
import { applyEdits, mapOffset, type OffsetMap } from 'postext/annotate';
import { createLayoutWorker, type LayoutWorkerHandle } from 'postext/worker';
import { createViewer } from '../viewer.js';
import type { ViewerCaret } from '../types.js';
import type { ViewerEditEvent } from '../edit/types.js';
import { applyEdit } from '../markdown/applyEdit.js';
import { between } from '../markdown/settle.js';
import { readCaret } from '../selection.js';
import { createHistory, type HistoryState } from './history.js';
import type { PageEditor, PageEditorEvents, PageEditorOptions } from './types.js';

let made = 0;

/** A caret of one text in the text after `maps`. */
function carry(caret: ViewerCaret, maps: readonly OffsetMap[]): ViewerCaret {
  let { anchor, focus } = caret;
  for (const map of maps) {
    anchor = mapOffset(map, anchor);
    focus = mapOffset(map, focus);
  }
  return { anchor, focus, affinity: caret.affinity };
}

export async function createPageEditor(container: HTMLElement, options: PageEditorOptions): Promise<PageEditor> {
  const name = `page-editor-${++made}`;
  const ownWorker: LayoutWorkerHandle | null = options.layout || options.worker ? null : createLayoutWorker();
  const worker = options.layout ? null : options.worker ?? ownWorker;
  let config: PostextConfig = options.config;
  let resources: Resource[] | undefined = options.resources;
  /** Counts the resource lists given: the worker keeps one per count. */
  let resourcesAt = 0;
  const content = (markdown: string): PostextContent => ({ markdown, ...(resources ? { resources } : {}), editing: true });
  const lay = (markdown: string): Promise<VDTDocument> | VDTDocument =>
    options.layout
      ? options.layout(content(markdown), config)
      : worker!.build(content(markdown), config, { tapesKey: name, resourcesKey: `${name}-${resourcesAt}` });

  let text = options.markdown;
  let selection: ViewerCaret | null = null;
  let destroyed = false;
  const history = createHistory({ groupMs: options.historyGroupMs, limit: options.historyLimit });
  const handlers = new Map<keyof PageEditorEvents, Set<(e: never) => void>>();
  const emit = <K extends keyof PageEditorEvents>(type: K, event: PageEditorEvents[K]) => {
    for (const h of handlers.get(type) ?? []) (h as (e: PageEditorEvents[K]) => void)(event);
  };

  /** The characters the worker has had its fonts prepared for. */
  const known = new Set<number>();
  /** Whether `given` holds a character none of the texts before had: its
   *  face may be in a file not loaded yet (another range of the family). */
  const fresh = (given: string): boolean => {
    let found = false;
    for (const ch of given) {
      const code = ch.codePointAt(0)!;
      if (known.has(code)) continue;
      known.add(code);
      found = true;
    }
    return found;
  };
  fresh(text);
  try {
    if (worker?.prepareFonts) await worker.prepareFonts(content(text), config, options.fonts);
  } catch (error) {
    ownWorker?.dispose();
    throw error;
  }
  let first: VDTDocument;
  try {
    first = await lay(text);
  } catch (error) {
    ownWorker?.dispose();
    throw error;
  }
  const viewer = createViewer(container, { ...options.viewer, document: first, markdown: text, editable: true });

  /** The text the pages show, and the edits made since: each a map from
   *  the text before it to the text after. */
  let shown = text;
  const ahead: OffsetMap[] = [];
  /** The layout on its way: the text it sets, the selection then, and how
   *  many of `ahead` it takes in. */
  let flight: { markdown: string; selection: ViewerCaret | null; taken: number; turn: number } | null = null;
  /** The person moved the caret on the pages while a layout was on its
   *  way: where, in the text those pages show. */
  let moved: ViewerCaret | null = null;
  /** The design changed: the same text is laid out again. */
  let stale = false;
  /** Fonts are on their way to the worker: no layout starts meanwhile. */
  let preparing = 0;
  let waiters: (() => void)[] = [];
  /** A change of the selection that is the editor's own doing. */
  let own = false;
  /** What lays a key's paragraph out ahead of the layout, for the design
   *  and the resources as they are. */
  let forecast: LayoutAhead | null = null;
  /** The pages show `shown` as laid out ahead: no layout has said so yet. */
  let guessed = false;
  /** The texts, counted: the one the editor holds and the one the pages show. */
  let turn = 0;
  let shownTurn = 0;

  const behind = () => shown !== text || stale || guessed;
  /** Nothing is on its way: whoever waits for the pages goes on. */
  const settle = (failed = false) => {
    if (flight || (behind() && !failed)) return;
    const done = waiters;
    waiters = [];
    done.forEach((resolve) => resolve());
  };

  /** Show a laid-out state. `sure`: a layout gave it (not one laid out ahead). */
  function show(doc: VDTDocument, markdown: string, caret: ViewerCaret | null, taken: number, sure = true, paint?: readonly LayoutAheadPaint[]): void {
    ahead.splice(0, taken);
    shown = markdown;
    const still = shown !== text;
    own = true;
    viewer.setDocument(doc, { markdown, caret, reveal: still ? 'keep' : 'caret', ...(paint ? { paint } : {}) });
    // Still behind: the next edits go on being told against the text.
    viewer.setPendingSelection(still ? selection : null);
    own = false;
    if (!still && sure) {
      emit('layout', { document: doc, markdown });
      ready();
    }
  }

  /** A handle of the turn `ready` waits for, or 0. */
  let readying = 0;
  /**
   * The caret's paragraph, laid out here while nothing else is asked of
   * the page (#1824): the first key at a place then costs what the keys
   * after it do (the paragraph as it was is laid out already), and the
   * first key of all does not wait for the engine's code to be compiled on
   * this thread, which no layout had run on. Asked for where the person put
   * the caret and after each layout; a paragraph readied already costs a
   * few comparisons.
   */
  function ready(): void {
    if (options.ahead === false || readying || destroyed) return;
    const run = (): void => {
      readying = 0;
      if (destroyed || !selection || selection.anchor !== selection.focus || shown !== text || stale || preparing || guessed || flight) return;
      try {
        forecast ??= createLayoutAhead({ content: { ...(resources ? { resources } : {}), editing: true }, config });
        forecast.edit(viewer.document, text, { start: selection.focus, end: selection.focus, text: '' });
      } catch {
        // The first key there is laid out as it was before this.
      }
    };
    const view = container.ownerDocument.defaultView;
    readying = view?.requestIdleCallback ? view.requestIdleCallback(run, { timeout: 500 }) : (setTimeout(run, 30) as unknown as number);
  }

  function request(): void {
    if (flight || destroyed || preparing || !behind()) {
      settle();
      return;
    }
    const mine = { markdown: text, selection, taken: ahead.length, turn };
    moved = null;
    stale = false;
    let result: Promise<VDTDocument> | VDTDocument;
    try {
      result = lay(text);
    } catch (error) {
      emit('error', { error });
      settle(true);
      return;
    }
    if (!(result instanceof Promise)) {
      guessed = false;
      shownTurn = mine.turn;
      show(result, mine.markdown, mine.selection, mine.taken);
      settle();
      return;
    }
    flight = mine;
    result.then(
      (doc) => {
        flight = null;
        if (destroyed) return;
        if (guessed && mine.turn < shownTurn) {
          // The pages show a later text, laid out ahead: this layout is
          // of a text before it, and the one of that text follows.
          request();
          return;
        }
        // The pages showed this text already, laid out ahead: the caret
        // is where the person has it now.
        const confirms = guessed && mine.turn === shownTurn && mine.turn === turn;
        guessed = false;
        shownTurn = mine.turn;
        // A caret the person placed since is carried into this text.
        const caret = confirms ? selection : moved ? carry(moved, ahead.slice(0, mine.taken)) : mine.selection;
        moved = null;
        show(doc, mine.markdown, caret, mine.taken);
        request();
      },
      (error: unknown) => {
        flight = null;
        if (destroyed) return;
        emit('error', { error });
        settle(true);
      },
    );
  }

  /** Lay the text out once the worker has the fonts it is set in. */
  function prepare(): void {
    if (!worker?.prepareFonts) {
      request();
      return;
    }
    preparing++;
    void worker.prepareFonts(content(text), config, options.fonts)
      .then(() => undefined, (error: unknown) => emit('error', { error }))
      .then(() => {
        preparing--;
        if (!destroyed) request();
      });
  }

  /** The edit being applied was laid out ahead and shown. */
  let laidAhead = false;
  /** While an edit event that may be laid out ahead is applied, the
   *  window to ask the frame that shows it of; and the frame asked. */
  let early: (Window & typeof globalThis) | null = null;
  let frame = 0;

  /** Whether `e` is of the kind that may be laid out ahead, on pages that
   *  show the text: a key typed or taken back, Enter and the key that joins
   *  two paragraphs included (#1843); not what is pasted or dropped. */
  function mayLayAhead(e: ViewerEditEvent): boolean {
    if (options.ahead === false || shown !== text || stale || preparing || destroyed) return false;
    return !e.dataTransfer;
  }

  /** The edit that made `before` the text, laid out here when it leaves
   *  its paragraph on the same lines (#1792): the pages show the text at
   *  once, and the layout asked for next confirms them. */
  function layAhead(before: string): void {
    if (options.ahead === false) return;
    const most = Math.min(before.length, text.length);
    let head = 0;
    while (head < most && before.charCodeAt(head) === text.charCodeAt(head)) head++;
    let tail = 0;
    while (tail < most - head && before.charCodeAt(before.length - 1 - tail) === text.charCodeAt(text.length - 1 - tail)) tail++;
    try {
      forecast ??= createLayoutAhead({ content: { ...(resources ? { resources } : {}), editing: true }, config });
      const edit = { start: head, end: before.length - tail, text: text.slice(head, text.length - tail) };
      // The frame that shows the key, asked for before it is laid out; not
      // for a key the forecast declines at once (#1843).
      if (early && !frame && !forecast.declines(viewer.document, before, edit)) frame = early.requestAnimationFrame(() => undefined);
      const result = forecast.edit(viewer.document, before, edit);
      if (!result.document) return;
      guessed = true;
      laidAhead = true;
      shownTurn = turn;
      show(result.document, text, selection, ahead.length, false, result.paint);
    } catch {
      // The layout on its way shows the text.
    }
  }

  /** The text became `next`: tell, and lay it out. `put` is what the
   *  change brought in, when it is known. */
  function change(next: HistoryState, map: OffsetMap, inputType: string, put?: string): void {
    const before = text;
    turn++;
    text = next.markdown;
    selection = next.selection;
    ahead.push(map);
    own = true;
    viewer.setPendingSelection(selection ?? { anchor: 0, focus: 0, affinity: 'downstream' });
    own = false;
    emit('change', { markdown: text, selection, inputType, map });
    // A character no text before had may need another file of its family.
    if (fresh(put ?? text)) {
      prepare();
      return;
    }
    // On pages that show the text before this edit, and the design as it is.
    if (shown === before && !stale && !preparing && !destroyed) layAhead(before);
    request();
  }

  function apply(edit: Parameters<PageEditor['apply']>[0], composing = false): boolean {
    const at = edit.range ?? (selection ? { start: Math.min(selection.anchor, selection.focus), end: Math.max(selection.anchor, selection.focus) } : null);
    if (!at) return false;
    // What was copied from a page of Postext comes with its Markdown.
    const markdown = edit.inputType === 'insertFromPaste' || edit.inputType === 'insertFromDrop' ? edit.dataTransfer?.getData('text/markdown') : '';
    const result = markdown
      ? applyEdit(text, { inputType: edit.inputType, range: at, text: markdown }, { syntax: 'markdown', parse: options.parse })
      : applyEdit(text, { ...edit, range: at }, { syntax: options.syntax, parse: options.parse });
    if (!result) {
      // A composition that ends on the text its last state put.
      if (edit.inputType === 'insertFromComposition') history.seal();
      return false;
    }
    const before = { markdown: text, selection };
    const after = { markdown: result.markdown, selection: result.selection };
    history.push(before, after, composing ? 'insertCompositionText' : edit.inputType, Date.now());
    change(after, result.map, edit.inputType, result.edits.map((e) => e.text).join(''));
    return true;
  }

  function step(to: HistoryState | null, inputType: 'historyUndo' | 'historyRedo'): boolean {
    if (!to) return false;
    change(to, applyEdits(text, between(text, to.markdown)).map, inputType);
    return true;
  }

  const offEdit = viewer.on('edit', (e: ViewerEditEvent) => {
    options.onEdit?.(e);
    if (e.defaultPrevented) return;
    if (e.inputType === 'historyUndo') step(history.undo(), 'historyUndo');
    else if (e.inputType === 'historyRedo') step(history.redo(), 'historyRedo');
    else {
      // The frame that shows the letter is asked for before the letter is
      // laid out (#1824), in `layAhead`. A frame the screen begins while
      // this task runs is then held for it and paints the letter as the
      // task ends; asked for at the end, as the pages are given the letter,
      // it is the frame after that one, 16.7 ms later. Not for a key that
      // waits for its layout whatever its paragraph does (a paste, pages
      // behind the text, a key the forecast declines): a frame on its way
      // holds the worker's answer back (#1803); and cancelled when the key
      // was not laid out ahead.
      early = mayLayAhead(e) ? container.ownerDocument.defaultView : null;
      frame = 0;
      laidAhead = false;
      try {
        apply(e, e.composing);
      } finally {
        if (early && frame && !laidAhead) early.cancelAnimationFrame(frame);
        early = null;
        frame = 0;
      }
    }
  });
  const offCaret = viewer.on('caretchange', (e) => {
    if (own) return;
    // Placed on the pages, which may be behind the text.
    selection = e.caret ? carry(e.caret, ahead) : null;
    history.seal();
    if (shown === text) {
      ready();
      return;
    }
    moved = e.caret;
    own = true;
    viewer.setPendingSelection(selection);
    own = false;
  });

  return {
    viewer,
    get markdown() {
      return text;
    },
    get selection() {
      return selection;
    },
    get canUndo() {
      return history.canUndo;
    },
    get canRedo() {
      return history.canRedo;
    },
    setMarkdown(markdown, given) {
      const next = { markdown, selection: given?.selection !== undefined ? readCaret(given.selection) : selection ? carry(selection, [applyEdits(text, between(text, markdown)).map]) : null };
      if (markdown === text && given?.selection === undefined) return;
      if (given?.history === 'keep') history.push({ markdown: text, selection }, next, 'set', Date.now());
      else history.clear();
      const map = applyEdits(text, between(text, markdown)).map;
      if (markdown === text) {
        selection = next.selection;
        if (shown === text) viewer.setCaret(selection);
        else viewer.setPendingSelection(selection);
        return;
      }
      change(next, map, 'set');
    },
    setConfig(next, list) {
      config = next;
      forecast = null;
      if (list) {
        resources = list;
        resourcesAt++;
      }
      stale = true;
      // The faces the new design asks for go to the worker first.
      prepare();
    },
    apply: (edit) => apply(edit),
    undo: () => step(history.undo(), 'historyUndo'),
    redo: () => step(history.redo(), 'historyRedo'),
    settled() {
      if (!flight && !behind()) return Promise.resolve();
      return new Promise((resolve) => waiters.push(resolve));
    },
    on(type, handler) {
      let set = handlers.get(type);
      if (!set) handlers.set(type, (set = new Set()));
      set.add(handler as (e: never) => void);
      return () => set.delete(handler as (e: never) => void);
    },
    destroy() {
      if (destroyed) return;
      destroyed = true;
      offEdit();
      offCaret();
      viewer.destroy();
      ownWorker?.dispose();
      handlers.clear();
      waiters.forEach((resolve) => resolve());
      waiters = [];
    },
  };
}
