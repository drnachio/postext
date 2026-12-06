import { describe, expect, it } from 'vitest';
import type { VDTDocument } from 'postext';
import { createSelection, type Change } from '../select.js';
import { DEFAULT_LABELS } from '../labels.js';
import { readSelection } from '../selection.js';
import type { ViewerState } from '../state.js';
import type { ViewerCaret, ViewerEvents, ViewerOptions } from '../types.js';

// #1796: the order and the contents of what a selection tells, for what
// the host sets and for what the person asks, with the selection held by
// the viewer and by the host. The gestures themselves (which press asks
// for what) are driven in Chrome (e2e/select.mjs).

const MD = 'The keeper walked the hives at dawn.';

function model(options: Partial<ViewerOptions> = {}) {
  const log: { type: keyof ViewerEvents; event: Record<string, unknown> }[] = [];
  const doc = { pages: [], blocks: [] } as unknown as VDTDocument;
  const s = {
    options: { document: doc, ...options },
    labels: DEFAULT_LABELS,
    doc,
    markdown: MD,
    views: [],
    layout: { boxes: [], width: 0, height: 0 },
    zoom: 1,
    inset: 0,
    selection: null,
    selectionRects: new Map(),
    caret: null,
    caretLine: null,
    caretGoal: undefined,
    live: { textContent: '' },
    emit(type: keyof ViewerEvents, event: unknown) {
      log.push({ type, event: event as Record<string, unknown> });
      if (type === 'selectionrequest') onRequest?.(event as ViewerEvents['selectionrequest']);
    },
  } as unknown as ViewerState;
  let onRequest: ((e: ViewerEvents['selectionrequest']) => void) | undefined;
  const sel = createSelection(s, () => {});
  return {
    s,
    sel,
    log,
    types: () => log.map((l) => l.type),
    last: (type: keyof ViewerEvents) => log.filter((l) => l.type === type).at(-1)?.event,
    clear: () => { log.length = 0; },
    refuse(fn: typeof onRequest) { onRequest = fn; },
  };
}

const at = (anchor: number, focus = anchor, affinity: ViewerCaret['affinity'] = 'downstream'): ViewerCaret => ({ anchor, focus, affinity });
const pointer = (more: Partial<Change> = {}): Change => ({ source: 'pointer', pageIndex: 0, ...more });

describe('a selection the viewer holds', () => {
  it('a press, a drag forwards and the release', () => {
    const m = model();
    m.sel.ask(at(4, 5), pointer());
    m.sel.ask(at(4, 10), pointer());
    m.sel.ask(at(4, 10), pointer({ final: true }));
    expect(m.types()).toEqual([
      'selectionrequest', 'selectionchange', 'caretchange',
      'selectionrequest', 'selectionchange', 'caretchange',
      'selectionrequest', 'select',
    ]);
    expect(m.last('select')).toMatchObject({ range: { start: 4, end: 10 }, anchor: 4, focus: 10, text: 'keeper', source: 'pointer', pageIndex: 0 });
    expect(m.last('selectionrequest')).toMatchObject({ anchor: 4, focus: 10, range: { start: 4, end: 10 }, text: 'keeper', source: 'pointer', final: true, pageIndex: 0 });
    expect(m.s.live.textContent).toBe('6 characters selected');
  });

  it('a drag backwards keeps its direction beside the ordered range', () => {
    const m = model();
    m.sel.ask(at(10, 4), pointer());
    m.sel.ask(at(10, 4), pointer({ final: true }));
    expect(m.last('select')).toMatchObject({ range: { start: 4, end: 10 }, anchor: 10, focus: 4 });
    expect(m.s.selection).toEqual({ start: 4, end: 10 });
    expect(m.s.caret).toEqual(at(10, 4));
  });

  it('a click clears the selection and holds its place; a click with none tells only the caret', () => {
    const m = model();
    m.sel.set(at(4, 10), { source: 'api' });
    m.clear();
    m.sel.ask(at(20), pointer({ final: true }));
    expect(m.types()).toEqual(['selectionrequest', 'selectionchange', 'select', 'caretchange']);
    expect(m.last('select')).toMatchObject({ range: null, anchor: 20, focus: 20, source: 'pointer' });
    expect(m.s.live.textContent).toBe('Selection cleared');
    m.clear();
    m.sel.ask(at(22), pointer({ final: true }));
    expect(m.types()).toEqual(['selectionrequest', 'caretchange']);
    // Off the text: no place is held.
    m.sel.ask(null, pointer({ final: true }));
    expect(m.last('selectionrequest')).toMatchObject({ anchor: null, focus: null, range: null });
    expect(m.last('caretchange')).toMatchObject({ caret: null, source: 'pointer' });
  });

  it('a double click, Shift + press from the anchor held, and Escape say what caused them', () => {
    const m = model();
    m.sel.ask(at(4, 10, 'upstream'), pointer({ final: true }));
    expect(m.types()).toEqual(['selectionrequest', 'selectionchange', 'select', 'caretchange']);
    // The host puts a caret; Shift + press extends from it.
    m.sel.set(at(11), { source: 'api', silent: true });
    m.clear();
    m.sel.ask(at(m.s.caret!.anchor, 17, 'upstream'), pointer());
    expect(m.last('selectionchange')).toMatchObject({ range: { start: 11, end: 17 }, anchor: 11, focus: 17, text: 'walked' });
    m.clear();
    m.sel.ask(at(17), { source: 'keyboard', final: true });
    expect(m.types()).toEqual(['selectionrequest', 'selectionchange', 'select', 'caretchange']);
    expect(m.last('select')).toMatchObject({ range: null, source: 'keyboard' });
    expect(m.last('selectionrequest')).toMatchObject({ source: 'keyboard', final: true });
    expect(m.last('select')).not.toHaveProperty('pageIndex');
  });

  it('a listener refuses a request and nothing changes', () => {
    const m = model();
    m.sel.set(at(4, 10), { source: 'api' });
    m.clear();
    m.refuse((e) => e.preventDefault());
    expect(m.sel.ask(at(20), pointer({ final: true }))).toBe(false);
    expect(m.types()).toEqual(['selectionrequest']);
    expect(m.last('selectionrequest')).toMatchObject({ defaultPrevented: true });
    expect(m.s.selection).toEqual({ start: 4, end: 10 });
  });

  it('what the host sets says so, and a silent one says nothing', () => {
    const m = model();
    m.sel.set(readSelection({ start: 4, end: 10 }, null), { source: 'api', final: true });
    expect(m.types()).toEqual(['selectionchange', 'select', 'caretchange']);
    expect(m.last('select')).toMatchObject({ source: 'api', anchor: 4, focus: 10 });
    expect(m.last('caretchange')).toMatchObject({ source: 'api', caret: at(4, 10, 'upstream') });
    m.clear();
    m.s.live.textContent = '';
    m.sel.set(readSelection({ start: 11, end: 17 }, m.s.caret, true), { source: 'api', final: true, silent: true });
    expect(m.types()).toEqual([]);
    expect(m.s.live.textContent).toBe('');
    expect(m.s.caret).toEqual(at(17, 11));
    // Clearing leaves the caret at its focus.
    m.sel.set(readSelection(null, m.s.caret), { source: 'api', final: true });
    expect(m.last('select')).toMatchObject({ range: null, anchor: 11, focus: 11 });
  });
});

describe('a selection the host holds', () => {
  it('reports each request and changes nothing until the host answers', () => {
    const m = model({ controlledSelection: true });
    expect(m.sel.ask(at(4, 10), pointer())).toBe(false);
    expect(m.sel.ask(at(4, 10), pointer({ final: true }))).toBe(false);
    expect(m.types()).toEqual(['selectionrequest', 'selectionrequest']);
    expect(m.s.selection).toBeNull();
    expect(m.s.caret).toBeNull();
    m.sel.set(at(4, 10), { source: 'api', silent: true });
    expect(m.types()).toEqual(['selectionrequest', 'selectionrequest']);
    expect(m.s.selection).toEqual({ start: 4, end: 10 });
    // Not silent, it says it came from the host.
    m.sel.set(at(4, 12), { source: 'api', final: true });
    expect(m.last('select')).toMatchObject({ source: 'api', focus: 12 });
  });

  it('gives the answer to a move across the lines the goal the move came with', () => {
    const m = model({ controlledSelection: true });
    m.sel.ask(at(30), { source: 'keyboard', final: true, goal: 123, reveal: true });
    m.sel.set(at(30), { source: 'api', silent: true });
    expect(m.s.caretGoal).toBe(123);
    // The same when the host answers inside its listener.
    m.refuse((e) => m.sel.set(at(e.focus!), { source: 'api', silent: true }));
    m.sel.ask(at(35), { source: 'keyboard', final: true, goal: 55 });
    expect(m.s.caret).toEqual(at(35));
    expect(m.s.caretGoal).toBe(55);
    m.refuse(undefined);
    // Another place than the one asked for: the goal is not that move's.
    m.sel.ask(at(40), { source: 'keyboard', final: true, goal: 77 });
    m.sel.set(at(41), { source: 'api', silent: true });
    expect(m.s.caretGoal).toBeUndefined();
  });
});
