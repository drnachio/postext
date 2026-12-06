/**
 * `createPageEditor` (#1791): writing on the page for a host that keeps
 * Markdown. The viewer says what the person did (`edit`), `applyEdit`
 * writes it into the Markdown, a layout worker sets the new text from the
 * page before the edit, and the viewer shows it with the caret where the
 * edit left it. The text is always the editor's: the pages follow it, an
 * edit or two behind while a layout is on its way.
 */
import type { PostextConfig, PostextContent, Resource, VDTDocument } from 'postext';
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
  let flight: { markdown: string; selection: ViewerCaret | null; taken: number } | null = null;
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

  const behind = () => shown !== text || stale;
  /** Nothing is on its way: whoever waits for the pages goes on. */
  const settle = (failed = false) => {
    if (flight || (behind() && !failed)) return;
    const done = waiters;
    waiters = [];
    done.forEach((resolve) => resolve());
  };

  /** Show a laid-out state. */
  function show(doc: VDTDocument, markdown: string, caret: ViewerCaret | null, taken: number): void {
    ahead.splice(0, taken);
    shown = markdown;
    const still = shown !== text;
    own = true;
    viewer.setDocument(doc, { markdown, caret, reveal: still ? 'keep' : 'caret' });
    // Still behind: the next edits go on being told against the text.
    viewer.setPendingSelection(still ? selection : null);
    own = false;
    if (!still) emit('layout', { document: doc, markdown });
  }

  function request(): void {
    if (flight || destroyed || preparing || !behind()) {
      settle();
      return;
    }
    const mine = { markdown: text, selection, taken: ahead.length };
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
      show(result, mine.markdown, mine.selection, mine.taken);
      settle();
      return;
    }
    flight = mine;
    result.then(
      (doc) => {
        flight = null;
        if (destroyed) return;
        // A caret the person placed since is carried into this text.
        const caret = moved ? carry(moved, ahead.slice(0, mine.taken)) : mine.selection;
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

  /** The text became `next`: tell, and lay it out. `put` is what the
   *  change brought in, when it is known. */
  function change(next: HistoryState, map: OffsetMap, inputType: string, put?: string): void {
    text = next.markdown;
    selection = next.selection;
    ahead.push(map);
    own = true;
    viewer.setPendingSelection(selection ?? { anchor: 0, focus: 0, affinity: 'downstream' });
    own = false;
    emit('change', { markdown: text, selection, inputType, map });
    // A character no text before had may need another file of its family.
    if (fresh(put ?? text)) prepare();
    else request();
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
    else apply(e, e.composing);
  });
  const offCaret = viewer.on('caretchange', (e) => {
    if (own) return;
    // Placed on the pages, which may be behind the text.
    selection = e.caret ? carry(e.caret, ahead) : null;
    history.seal();
    if (shown === text) return;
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
