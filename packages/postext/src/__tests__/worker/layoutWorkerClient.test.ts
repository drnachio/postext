import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { createLayoutWorker } from '../../worker/client.js';
import { cdnWorkerEntryUrl } from '../../worker/entryUrl.js';
import { documentFontFamilies, fontFaceDescriptors, unavailableFontFamilies } from '../../worker/fonts.js';
import { encodeCompactVdt } from '../../vdt/compact.js';
import { buildDocument } from '../../pipeline/index.js';
import type { ResponseMessage } from '../../worker/protocol.js';
import type { PostextConfig } from '../../types.js';

// Deterministic text measurement stub (no DOM in the node test env).
class StubCtx {
  font = '';
  measureText(s: string): { width: number } {
    return { width: s.length * 7 };
  }
}
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): StubCtx {
    return new StubCtx();
  }
};

/** A stand-in for `Worker`: records how it was started and lets a test
 *  post messages back to the client. */
class FakeWorker {
  static started: { url: string; options?: WorkerOptions }[] = [];
  static last: FakeWorker | null = null;
  listeners = new Map<string, ((event: unknown) => void)[]>();
  sent: unknown[] = [];
  constructor(url: string | URL, options?: WorkerOptions) {
    FakeWorker.started.push({ url: String(url), options });
    FakeWorker.last = this;
  }
  addEventListener(type: string, fn: (event: unknown) => void) {
    this.listeners.set(type, [...(this.listeners.get(type) ?? []), fn]);
  }
  postMessage(msg: unknown) { this.sent.push(msg); }
  terminate() {}
  reply(msg: ResponseMessage) { for (const fn of this.listeners.get('message') ?? []) fn({ data: msg }); }
}

const g = globalThis as unknown as { Worker?: unknown; location?: unknown };

describe('createLayoutWorker', () => {
  beforeEach(() => {
    FakeWorker.started = [];
    g.Worker = FakeWorker;
    g.location = { origin: 'https://app.example', href: 'https://app.example/editor/' };
  });
  afterEach(() => {
    delete g.Worker;
    delete g.location;
    vi.restoreAllMocks();
  });

  it('starts a worker entry on another origin (a CDN) through a same-origin blob module', async () => {
    const blobs: Blob[] = [];
    const create = URL.createObjectURL;
    vi.spyOn(URL, 'createObjectURL').mockImplementation((blob) => { blobs.push(blob as Blob); return create(blob as Blob); });
    const revoke = vi.spyOn(URL, 'revokeObjectURL');
    const layout = createLayoutWorker({ url: 'https://esm.sh/postext@1.4.2/worker/entry' });
    expect(FakeWorker.started).toHaveLength(1);
    expect(FakeWorker.started[0]!.url).toMatch(/^blob:/);
    expect(FakeWorker.started[0]!.options).toEqual({ type: 'module' });
    expect(await blobs[0]!.text()).toBe('import "https://esm.sh/postext@1.4.2/worker/entry";\n');
    layout.dispose();
    expect(revoke).toHaveBeenCalledWith(FakeWorker.started[0]!.url);
  });

  it('starts a same-origin worker entry directly', () => {
    createLayoutWorker({ url: '/assets/postext-worker.js' }).dispose();
    expect(FakeWorker.started).toEqual([{ url: 'https://app.example/assets/postext-worker.js', options: { type: 'module' } }]);
  });

  it('still starts the worker file next to the client by default (bundlers rewrite that URL)', () => {
    createLayoutWorker().dispose();
    expect(FakeWorker.started).toHaveLength(1);
    expect(FakeWorker.started[0]!.url).toMatch(/\/worker\/layout\.worker\.js$/);
  });

  it('asks for the native engine, and puts its settings in the documents it sends (#2725)', async () => {
    const fetch = vi.spyOn(globalThis, 'fetch').mockResolvedValue(new Response(new Uint8Array([0, 97, 115, 109, 1, 0, 0, 0])));
    const layout = createLayoutWorker({ worker: new FakeWorker('w') as unknown as Worker, measure: 'canvas', engine: 'native', sessionWasm: '/postext_session.wasm' });
    const worker = FakeWorker.last!;
    expect(fetch).toHaveBeenCalledWith('https://app.example/postext_session.wasm', expect.objectContaining({ signal: expect.any(AbortSignal) }));
    expect(worker.sent).toEqual([{ kind: 'useEngine', id: 1, engine: 'native', sessionWasm: expect.any(MessagePort) }]);
    const port = (worker.sent[0] as { sessionWasm: MessagePort }).sessionWasm;
    const received = new Promise<unknown>(resolve => { port.onmessage = ({ data }) => resolve(data); });
    const { config, blocks, ...tree } = buildDocument({ markdown: '# One\n\nText.' }, {});
    const bytes = () => encodeCompactVdt(tree as Parameters<typeof encodeCompactVdt>[0]).slice().buffer as ArrayBuffer;
    const stats = { passes: [], totalMs: 1, engine: 'native' as const };
    // The settings come once, with a build that was cancelled too.
    const abort = new AbortController();
    const first = layout.build({ markdown: 'x' }, {}, { signal: abort.signal });
    expect(worker.sent[1]).toMatchObject({ kind: 'build', id: 2 });
    abort.abort();
    await expect(first).rejects.toThrow('Aborted');
    expect(await received).toBeInstanceOf(WebAssembly.Module);
    port.close();
    worker.reply({ kind: 'engineSet', id: 1, engine: 'native' });
    worker.reply({ kind: 'built', id: 2, doc: null, stats, native: { tree: bytes(), configKey: 1, faces: [], config } });
    const second = layout.build({ markdown: 'x' }, {});
    worker.reply({ kind: 'built', id: 3, doc: null, stats, native: { tree: bytes(), configKey: 1, faces: [] } });
    const doc = await second;
    expect(doc.config).toBe(config);
    expect(doc.blocks.map((b) => b.id)).toEqual(blocks.map((b) => b.id));
    const back = layout.useEngine!('typescript');
    worker.reply({ kind: 'engineSet', id: 4, engine: 'typescript' });
    await expect(back).resolves.toEqual({ engine: 'typescript' });
    layout.dispose();
  });

  it('accepts numeric font weights', async () => {
    const layout = createLayoutWorker({ worker: new FakeWorker('x') as unknown as Worker });
    const registered = layout.registerFonts([{ family: 'EB Garamond', weight: 700, style: 'italic', buffer: new ArrayBuffer(8) }]);
    const sent = FakeWorker.last!.sent.find((m) => (m as { kind?: string }).kind === 'registerFonts');
    expect((sent as { faces: { weight: unknown }[] }).faces[0]!.weight).toBe('700');
    expect(fontFaceDescriptors({ weight: 700, style: 'italic' })).toEqual({ weight: '700', style: 'italic', unicodeRange: undefined });
    expect(fontFaceDescriptors({ weight: '400', style: 'normal', unicodeRange: 'U+0000-00FF' })).toEqual({ weight: '400', style: 'normal', unicodeRange: 'U+0000-00FF' });
    layout.dispose();
    await expect(registered).rejects.toThrow('Worker disposed');
  });

  it('measures from the font files by default, the canvas on request (#1945)', () => {
    const kinds = (w: FakeWorker) => w.sent.map((m) => (m as { kind?: string; measure?: string }).kind === 'measureWith' ? `measureWith ${(m as { measure: string }).measure}` : (m as { kind?: string }).kind);
    const byDefault = createLayoutWorker({ worker: new FakeWorker('x') as unknown as Worker });
    expect(kinds(FakeWorker.last!)[0]).toBe('measureWith harfbuzz');
    byDefault.dispose();
    const canvas = createLayoutWorker({ worker: new FakeWorker('x') as unknown as Worker, measure: 'canvas' });
    expect(kinds(FakeWorker.last!)).not.toContain('measureWith harfbuzz');
    canvas.dispose();
  });

  it('warns once per family the worker had to measure with a fallback font', async () => {
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => {});
    const fake = new FakeWorker('x');
    const layout = createLayoutWorker({ worker: fake as unknown as Worker });
    const doc = buildDocument({ markdown: 'Text.' });
    for (let round = 0; round < 2; round++) {
      const built = layout.build({ markdown: 'Text.' });
      const id = (fake.sent.at(-1) as { id: number }).id;
      fake.reply({ kind: 'built', id, doc, stats: { passes: [], totalMs: 1, missingFonts: ['EB Garamond'] } });
      await built;
    }
    const calls = warn.mock.calls.filter((c) => String(c[0]).includes('EB Garamond'));
    expect(calls).toHaveLength(1);
    expect(String(calls[0]![0])).toContain('registerFonts');
    layout.dispose();
  });

  it('sends the settings once while they read the same, under the number the worker holds them by (#1813)', () => {
    const layout = createLayoutWorker({ url: '/assets/postext-worker.js' });
    const worker = FakeWorker.last!;
    const sent = () => worker.sent.at(-1) as { config?: unknown; configKey?: number };
    const config: PostextConfig = { locale: 'en' };
    void layout.build({ markdown: 'One.' }, config).catch(() => undefined);
    expect(sent()).toMatchObject({ config, configKey: 1 });
    // The same settings, whatever object they come in: left out.
    void layout.build({ markdown: 'Two.' }, structuredClone(config)).catch(() => undefined);
    expect(sent().config).toBeUndefined();
    expect(sent().configKey).toBe(1);
    // The object changed in place: sent again, under another number.
    config.locale = 'es';
    void layout.build({ markdown: 'Three.' }, config).catch(() => undefined);
    expect(sent()).toMatchObject({ config, configKey: 2 });
    // A build with no settings names none.
    void layout.build({ markdown: 'Four.' }).catch(() => undefined);
    expect(sent().config).toBeUndefined();
    expect(sent().configKey).toBeUndefined();
    layout.dispose();
  });
});

describe('cdnWorkerEntryUrl', () => {
  it('finds the worker entry of an esm.sh-style build on another origin', () => {
    expect(cdnWorkerEntryUrl('https://esm.sh/postext@1.4.2/es2022/worker.mjs', 'https://app.example'))
      .toBe('https://esm.sh/postext@1.4.2/worker/entry');
    expect(cdnWorkerEntryUrl('https://esm.sh/postext@1.4.2/es2022/worker.bundle.mjs', 'https://app.example'))
      .toBe('https://esm.sh/postext@1.4.2/worker/entry');
    expect(cdnWorkerEntryUrl('https://cdn.example/esm/postext@2.0.0-beta.1/esnext/dist/worker/client.js', undefined))
      .toBe('https://cdn.example/esm/postext@2.0.0-beta.1/worker/entry');
  });

  it('handles the esm.sh URLs of ?deps=, ?external=, ?alias= and the external-all *postext form', () => {
    // `?deps=` / `?external=` / `?alias=` add an `X-…` segment after the
    // version; `*postext` marks every dependency external. A module worker
    // has no import map, so the worker entry is always the plain build.
    expect(cdnWorkerEntryUrl('https://esm.sh/postext@1.4.2/X-ZGZmbGF0ZUAwLjguMg/es2022/worker.mjs', 'https://app.example'))
      .toBe('https://esm.sh/postext@1.4.2/worker/entry');
    expect(cdnWorkerEntryUrl('https://esm.sh/postext@1.4.2/X-ZWZmbGF0ZQ/es2022/worker.development.mjs', 'https://app.example'))
      .toBe('https://esm.sh/postext@1.4.2/worker/entry');
    expect(cdnWorkerEntryUrl('https://esm.sh/*postext@1.4.2/es2022/worker.mjs', 'https://app.example'))
      .toBe('https://esm.sh/postext@1.4.2/worker/entry');
    expect(cdnWorkerEntryUrl('https://esm.sh/v135/*postext@1.4.2/X-YWZmbGF0ZTpmZmxhdGVAMC44LjE/esnext/worker.mjs', 'https://app.example'))
      .toBe('https://esm.sh/v135/postext@1.4.2/worker/entry');
    // Another package whose name ends in "postext" is not this one.
    expect(cdnWorkerEntryUrl('https://esm.sh/notpostext@1.0.0/es2022/worker.mjs', 'https://app.example')).toBeNull();
  });

  it('leaves bundled, same-origin and unrecognised module URLs to the default', () => {
    expect(cdnWorkerEntryUrl('file:///repo/node_modules/postext/dist/worker/client.js', 'https://app.example')).toBeNull();
    expect(cdnWorkerEntryUrl('https://app.example/_next/static/chunks/postext@1.4.2/es2022/x.js', 'https://app.example')).toBeNull();
    expect(cdnWorkerEntryUrl('https://cdn.jsdelivr.net/npm/postext@1.4.2/dist/worker/client.js', 'https://app.example')).toBeNull();
  });
});

describe('worker font check', () => {
  it('lists the families the laid-out text uses', () => {
    const doc = buildDocument(
      { markdown: '# Title\n\nBody *text* here.' },
      { bodyText: { fontFamily: 'EB Garamond' }, headings: { fontFamily: 'Optima 105' } },
    );
    const families = documentFontFamilies(doc);
    expect(families).toContain('EB Garamond');
    expect(families).toContain('Optima 105');
  });

  it('reports a family whose text measures like the generic fallbacks', () => {
    // A measurer where only "Installed Sans" changes the width.
    const measure = (font: string, text: string) => text.length * (font.includes('Installed Sans') ? 9 : 7);
    expect(unavailableFontFamilies(['Installed Sans', 'Web Font Serif'], measure)).toEqual(['Web Font Serif']);
  });
});
