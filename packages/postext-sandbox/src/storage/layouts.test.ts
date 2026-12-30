import '../worker/checkoutEngine.test-helper.js';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { ChapterLayout } from '../book/types.js';

const store = vi.hoisted(() => ({ put: [] as unknown[], kept: new Map<string, unknown>() }));
vi.mock('./blobStore.js', () => ({
  LAYOUTS_STORE: 'layouts',
  hasIndexedDB: () => true,
  runInStore: async (_name: string, _mode: string, run: (s: unknown) => unknown) => run({
    put: (value: { chapterId: string }) => { store.put.push(value); store.kept.set(value.chapterId, value); return {}; },
    getAll: () => [...store.kept.values()],
    getAllKeys: () => [...store.kept.keys()],
    delete: (key: string) => { store.kept.delete(key); },
  }),
}));

import { layoutEngineKey } from '../book/layoutKeys.js';
import { adoptLayoutEngine } from '../worker/layoutEngine.js';
import { deleteChapterLayouts, getChapterLayouts, pruneChapterLayoutStore, putChapterLayouts } from './layouts.js';

const layout = (chapterId: string, over: Partial<ChapterLayout> = {}): ChapterLayout => ({
  chapterId, markdown: '# A', configKey: 'c', resourcesKey: 'r', engine: 'e', continuationKey: 'k', pageCount: 3, leadingBlankPages: 0,
  firstContentPageNumber: { delta: 0 }, firstContentPageFormat: 'decimal', lastPageNumber: { delta: 2 }, lastPageFormat: 'decimal', outlinePages: [], outlineKey: '', ...over,
});

describe('the stored chapter records (#757)', () => {
  it('never hold a layout made without a face it asked for', async () => {
    const whole = layout('a');
    await putChapterLayouts([whole, layout('b', { withoutFaces: true })]);
    expect(store.put).toEqual([whole]);
    // Nothing but such records: no transaction at all.
    store.put.length = 0;
    await putChapterLayouts([layout('b', { withoutFaces: true })]);
    expect(store.put).toEqual([]);
  });
});

describe('the records of the two engines (#2805)', () => {
  afterEach(() => { adoptLayoutEngine(); store.kept.clear(); });

  it('stand side by side, each read by its own engine', async () => {
    const typescript = layout('a', { engine: layoutEngineKey() });
    await putChapterLayouts([typescript]);
    adoptLayoutEngine({ engine: 'native', id: 'x' });
    expect(await getChapterLayouts(['a'])).toEqual({});
    const native = layout('a', { engine: layoutEngineKey(), engineFallback: 'a jump' });
    await putChapterLayouts([native]);
    expect(await getChapterLayouts(['a', 'b'])).toEqual({ a: native });
    adoptLayoutEngine();
    expect(await getChapterLayouts(['a'])).toEqual({ a: typescript });
  });

  it('go together when their chapter does', async () => {
    store.kept.clear();
    adoptLayoutEngine({ engine: 'native', id: 'x' });
    for (const id of ['a', 'b', 'c']) await putChapterLayouts([layout(id), layout(id, { engine: layoutEngineKey() })]);
    expect(store.kept.size).toBe(6);
    await deleteChapterLayouts(['a']);
    await pruneChapterLayoutStore(new Set(['c']));
    expect([...store.kept.keys()]).toEqual(['c', 'c|native']);
  });
});
