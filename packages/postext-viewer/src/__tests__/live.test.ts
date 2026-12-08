import { describe, expect, it } from 'vitest';
import type { VDTDocument } from 'postext';
import { changedOptions, effectsOf, type LiveKey, type OptionEffects } from '../live.js';
import { planMounts } from '../mounts.js';
import type { ViewerLayer, ViewerOptions } from '../types.js';

// #1797: what a change of options asks to be done again, and which
// mounts of a page stand. The viewer doing it is driven in Chrome
// (e2e/live.mjs).

const held: ViewerOptions = {
  document: {} as VDTDocument,
  selectable: true,
  gap: 16,
  render: { showBaselineGrid: false } as ViewerOptions['render'],
  labels: { viewer: 'Pages' },
  geometry: { ownChapter: 2 },
};
const none: OptionEffects = { caret: false, labels: false, marks: false, selection: false, layout: false, pages: false, window: false };
const only = (...on: (keyof OptionEffects)[]) => ({ ...none, ...Object.fromEntries(on.map((k) => [k, true])) });

describe('setOptions', () => {
  it('takes an option given with the value it has for no change', () => {
    expect(changedOptions(held, { selectable: true, gap: 16 })).toEqual([]);
    // Plain data is compared by what it holds: a new object each call is fine.
    expect(changedOptions(held, { render: { showBaselineGrid: false } as ViewerOptions['render'], labels: { viewer: 'Pages' }, geometry: { ownChapter: 2 } })).toEqual([]);
    expect(changedOptions(held, { render: { showBaselineGrid: true } as ViewerOptions['render'], gap: 24, selectable: true })).toEqual(['render', 'gap']);
    // No value and an empty one are the same for plain data.
    expect(changedOptions({ document: held.document }, { render: {} as ViewerOptions['render'], marks: {}, labels: undefined })).toEqual([]);
    // A function is another one when it is another object.
    expect(changedOptions({ ...held, paintPage: () => {} }, { paintPage: () => {} })).toEqual(['paintPage']);
    // An option never given differs from any value.
    expect(changedOptions(held, { trim: false, overscan: 2 })).toEqual(['trim', 'overscan']);
  });

  it('does again only what each option needs', () => {
    const each: Record<LiveKey, OptionEffects> = {
      selectable: only('caret'),
      caret: only('caret'),
      controlledSelection: none,
      clickDistance: none,
      copyText: none,
      labels: only('labels'),
      geometry: only('marks', 'selection'),
      marks: only('marks'),
      trim: only('layout', 'pages'),
      gap: only('layout'),
      minZoom: only('layout'),
      maxZoom: only('layout'),
      render: only('pages'),
      paintPage: only('pages'),
      paintsPage: only('pages'),
      overscan: only('window'),
      pageAttributes: only('labels'),
      landmark: only('labels'),
      focusable: only('labels'),
      zoomKeys: none,
      zoomWheel: none,
      spread: only('layout', 'labels'),
    };
    for (const [key, effects] of Object.entries(each)) expect(effectsOf([key as LiveKey]), key).toEqual(effects);
    expect(effectsOf(['labels', 'gap', 'render'])).toEqual(only('labels', 'layout', 'pages'));
    expect(effectsOf([])).toEqual(none);
  });
});

describe('the mounts of a page', () => {
  const mount = () => {};
  const kept: ViewerLayer = { id: 'kept', mount, update: () => {} };
  const plain: ViewerLayer = { id: 'plain', mount };
  const paints: ViewerLayer = { id: 'paints', paint: () => {} };
  const layers = [kept, plain, paints];
  const mounted = new Map([[kept.id, kept], [plain.id, plain]]);
  const steps = (m: Map<string, ViewerLayer>, l: ViewerLayer[], reason: Parameters<typeof planMounts>[2]) =>
    Object.fromEntries(planMounts(m, l, reason).map((s) => [s.id, s.step]));

  it('mounts what is not there, in the layers\' order, and only the layers that mount', () => {
    expect(planMounts(new Map(), layers, 'page')).toEqual([{ id: 'kept', step: 'mount' }, { id: 'plain', step: 'mount' }]);
  });

  it('updates a layer that has `update` and mounts the others again, where 0.2 did', () => {
    for (const reason of ['page', 'marks', 'refresh'] as const) expect(steps(mounted, layers, reason), reason).toEqual({ kept: 'update', plain: 'remount' });
  });

  it('tells a zoom to the layers that follow it and leaves the others alone', () => {
    expect(steps(mounted, layers, 'tell')).toEqual({ kept: 'update', plain: 'keep' });
  });

  it('leaves every other mount alone when a layer is added, removed or replaced', () => {
    const added: ViewerLayer = { id: 'added', mount };
    expect(steps(mounted, [...layers, added], 'layers')).toEqual({ kept: 'keep', plain: 'keep', added: 'mount' });
    expect(steps(mounted, [kept, paints], 'layers')).toEqual({ kept: 'keep', plain: 'unmount' });
    const again: ViewerLayer = { id: 'plain', mount, update: () => {} };
    expect(steps(mounted, [kept, again], 'layers')).toEqual({ kept: 'keep', plain: 'remount' });
    // A layer that stopped mounting loses its mount.
    expect(steps(mounted, [kept, { id: 'plain', paint: () => {} }], 'refresh')).toEqual({ kept: 'update', plain: 'unmount' });
  });
});
