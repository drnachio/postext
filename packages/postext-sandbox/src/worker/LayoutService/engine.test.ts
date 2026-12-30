import '../checkoutEngine.test-helper.js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { PostextContent, VDTDocument } from 'postext';
import type { BuildStats, LayoutWorkerHandle } from 'postext/worker';
import type { Chapter } from '../../book/types.js';

// The native engine in the layout service and the notices of what it did
// not lay out (#2805).

vi.mock('../../controls/fonts/fontLoader.js', async (original) => ({
  ...(await original<object>()),
  configFontUses: () => new Map(), collectStandInPayloads: async () => [], loadFacesForText: async () => {}, loadFont: async () => {},
}));

const { createLayoutService } = await import('../LayoutService.js');
const { adoptLayoutEngine, configureLayoutEngine } = await import('../layoutEngine.js');
const { engineFallbackOf, forgetEngineFallbacks, noteEngineFallback, notedEngineFallbacks } = await import('../engineFallback.js');
const { COVER_CLIENT, engineNotices } = await import('../../book/engineNotices.js');
const { composeBookMemo } = await import('../../book/compose.js');
const { engineWarnings } = await import('../../warnings/compute/engine.js');
const { detailFor, titleFor } = await import('../../sidebar/WarningsPanel.js');
const { warningCategory } = await import('../../warnings/categories.js');
const { DEFAULT_LABELS: defaultLabels } = await import('../../types/defaultLabels.js');

const module = new WebAssembly.Module(new Uint8Array([0, 0x61, 0x73, 0x6d, 1, 0, 0, 0]));

/** A worker that answers each build with the next of `stats`. */
function worker(stats: Partial<BuildStats>[], set: { engine: 'typescript' | 'native'; reason?: string } = { engine: 'native' }) {
  const calls: string[] = [];
  const handle: LayoutWorkerHandle = {
    registerFonts: async () => {}, unregisterFonts: async () => {}, warm: async () => {}, dispose: () => {},
    useEngine: async (engine, options) => { calls.push(`${engine} ${options?.sessionWasm === module}`); return set; },
    build: async (content, _config, options) => {
      calls.push(content.markdown);
      options?.onStats?.({ passes: [], totalMs: 1, ...(stats.length > 1 ? stats.shift()! : stats[0]!) });
      return { pages: [], blocks: [] } as unknown as VDTDocument;
    },
  };
  const service = createLayoutService({ handle });
  const build = (markdown: string, clientId = 'canvas') => service.build({ clientId, priority: 'preview', content: { markdown } as PostextContent, config: {} });
  return { calls, build };
}

beforeEach(() => { adoptLayoutEngine({ engine: 'native', module, id: 'x' }); });
afterEach(() => { configureLayoutEngine(); adoptLayoutEngine(); forgetEngineFallbacks(); });

describe('the layout service', () => {
  it('gives the worker the module once, before the first build', async () => {
    const { calls, build } = worker([{ engine: 'native' }]);
    expect(engineFallbackOf(await build('a'))).toBeUndefined();
    await build('b');
    expect(calls).toEqual(['native true', 'a', 'b']);
    expect(notedEngineFallbacks()).toEqual([]);
  });

  it('says nothing to the worker with the TypeScript engine', async () => {
    adoptLayoutEngine();
    const { calls, build } = worker([{ engine: 'typescript' }]);
    expect(engineFallbackOf(await build('a'))).toBeUndefined();
    expect(calls).toEqual(['a']);
  });

  it('keeps why a document was not for the native engine, also when it comes stored', async () => {
    const { build } = worker([{ engine: 'typescript', engineReason: 'a jump' }, { cached: true }, { engine: 'native' }]);
    expect(engineFallbackOf(await build('a'))).toBe('a jump');
    expect(engineFallbackOf(await build('a'))).toBe('a jump');
    expect(notedEngineFallbacks()).toMatchObject([{ client: 'canvas', reason: 'a jump' }]);
    expect(engineFallbackOf(await build('a'))).toBeUndefined();
    expect(notedEngineFallbacks()).toEqual([]);
  });

  it('keeps why the worker did not take the module', async () => {
    const { build } = worker([{ engine: 'typescript' }], { engine: 'typescript', reason: 'out of memory' });
    expect(engineFallbackOf(await build('a'))).toBe('out of memory');
  });
});

describe('the notices', () => {
  const chapters = [
    { id: 'one', title: 'One', markdown: '# One' }, { id: 'two', title: 'Two', markdown: '# Two' },
  ] as unknown as Chapter[];

  it('name the chapters, the book, the cover and the editions', () => {
    noteEngineFallback('pdf', composeBookMemo(chapters, 'two').markdown, 'a jump');
    noteEngineFallback('html', composeBookMemo(chapters).markdown, 'too long');
    noteEngineFallback(COVER_CLIENT, 'print/cover', 'a picture');
    noteEngineFallback('edition:p1|es', 'texto', 'a table');
    const notices = engineNotices(chapters);
    expect(notices).toEqual([
      { part: 'chapter', reason: 'a jump', chapter: 1, chapterId: 'two', title: 'Two' },
      { part: 'book', reason: 'too long' },
      { part: 'cover', reason: 'a picture' },
      { part: 'edition', reason: 'a table', locale: 'es' },
    ]);
    const warnings = engineWarnings(notices);
    expect(new Set(warnings.map((w) => w.id)).size).toBe(4);
    expect(warnings[0]).toMatchObject({ chapterId: 'two', chapterIndex: 1 });
    for (const { payload } of warnings) {
      expect(warningCategory(payload.kind)).toBe('system');
      expect(titleFor(payload, defaultLabels)).toBe('Laid out by the TypeScript engine');
      expect(detailFor(payload, defaultLabels, 'en')).toContain((payload as { reason: string }).reason);
      expect(detailFor(payload, defaultLabels, 'en')).not.toContain('__');
    }
  });

  it('read the reason that a stored record keeps', () => {
    const plan = { byId: { one: { layout: { engineFallback: 'a jump' } } } } as never;
    expect(engineNotices(chapters, plan)).toMatchObject([{ part: 'chapter', chapterId: 'one', reason: 'a jump' }]);
  });

  it('are one for the session when the module did not load, and none without the option', () => {
    adoptLayoutEngine({ engine: 'typescript', reason: 'HTTP 404' });
    const [notice, ...rest] = engineNotices(chapters);
    expect(rest).toEqual([]);
    const [warning] = engineWarnings([notice!]);
    expect(titleFor(warning!.payload, defaultLabels)).toBe('Native engine not available');
    expect(detailFor(warning!.payload, defaultLabels, 'en')).toBe('The TypeScript engine lays out this book: HTTP 404');
    adoptLayoutEngine();
    noteEngineFallback('pdf', composeBookMemo(chapters, 'two').markdown, 'a jump');
    expect(engineNotices(chapters)).toEqual([]);
  });
});
