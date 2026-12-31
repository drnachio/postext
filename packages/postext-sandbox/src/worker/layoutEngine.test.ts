import './checkoutEngine.test-helper.js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

// The engine the Sandbox lays out with (#2805): settled once, the module
// fetched only when asked for, and every failure with its reason.

const session = vi.hoisted(() => ({ fails: null as string | null, lacks: '', close: vi.fn() }));
vi.mock('postext/session', () => ({
  SessionLibrary: {
    fromWasm: async () => {
      if (session.fails) throw new Error(session.fails);
      // It can do whatever it is asked about, but for what it lacks.
      const capabilities = () => new Proxy({}, { get: (_, ability) => ability !== session.lacks });
      return { session: () => ({ capabilities, close: session.close }) };
    },
  },
}));

const { ENGINE_LOAD_LIMIT_MS, configureLayoutEngine, editorEngineReady, layoutEngine, moduleId, prepareEditorEngine, settledLayoutEngine } = await import('./layoutEngine.js');
const { isNativeEngineKey, layoutEngineKey, takesRecordsOf } = await import('../book/layoutKeys.js');
const { POSTEXT_VERSION } = await import('postext');

/** The smallest module, and another build of it (an empty custom section). */
const MODULE = new Uint8Array([0, 0x61, 0x73, 0x6d, 1, 0, 0, 0]);
const OTHER = new Uint8Array([...MODULE, 0, 2, 1, 0x61]);
const request = vi.fn<(url: string, init: { signal: AbortSignal }) => Promise<Response>>();
const native = (sessionWasmUrl = '/session.wasm') => configureLayoutEngine({ engine: 'native', sessionWasmUrl });

beforeEach(() => {
  session.fails = null;
  session.lacks = '';
  session.close.mockClear();
  request.mockReset().mockImplementation(async () => new Response(MODULE));
  vi.stubGlobal('fetch', request);
});
afterEach(() => {
  configureLayoutEngine();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe('the TypeScript engine', () => {
  it('is in effect without being asked for, with the keys it always had, and fetches nothing', async () => {
    for (const options of [{}, { engine: 'typescript' as const, sessionWasmUrl: '/session.wasm' }]) {
      configureLayoutEngine(options);
      expect(layoutEngine()).toEqual({ engine: 'typescript' });
      expect(layoutEngineKey()).toBe(`${POSTEXT_VERSION}/4`);
      expect(await settledLayoutEngine()).toEqual({ engine: 'typescript' });
    }
    expect(request).not.toHaveBeenCalled();
  });
});

describe('the native engine', () => {
  it('settles once, on the first call, with a key of its own', async () => {
    native();
    expect(layoutEngine()).toBeNull();
    const loading = layoutEngineKey();
    expect(loading).toBe(`${POSTEXT_VERSION}/4/loading`);
    expect(request).not.toHaveBeenCalled();
    const [a, b] = await Promise.all([settledLayoutEngine(), settledLayoutEngine()]);
    expect(b).toBe(a);
    expect(a).toMatchObject({ engine: 'native', id: moduleId(MODULE.buffer) });
    expect(a.module).toBeInstanceOf(WebAssembly.Module);
    expect(request).toHaveBeenCalledTimes(1);
    expect(session.close).toHaveBeenCalledTimes(1);
    expect(layoutEngineKey()).toBe(`${POSTEXT_VERSION}/4/native-${a.id}`);
    // The same wish again (strict mode, another mount) keeps it.
    native();
    expect(layoutEngine()).toBe(a);
  });

  it('has another key in another build of the module', async () => {
    native();
    await settledLayoutEngine();
    const first = layoutEngineKey();
    request.mockImplementation(async () => new Response(OTHER));
    native('/other.wasm');
    await settledLayoutEngine();
    expect(isNativeEngineKey(layoutEngineKey())).toBe(true);
    expect(layoutEngineKey()).not.toBe(first);
  });

  it('takes the records of its own build only, and does not load to refuse a TypeScript one', async () => {
    const typescript = layoutEngineKey();
    expect(await takesRecordsOf(typescript)).toBe(true);
    native();
    expect(await takesRecordsOf(typescript)).toBe(false);
    expect(request).not.toHaveBeenCalled();
    expect(await takesRecordsOf(`${typescript}/native-${moduleId(MODULE.buffer)}`)).toBe(true);
    expect(await takesRecordsOf(`${typescript}/native-${moduleId(OTHER.buffer)}`)).toBe(false);
    expect(await takesRecordsOf(typescript)).toBe(false);
  });
});

describe('a native engine that cannot be used', () => {
  const failed = async (reason: RegExp) => {
    const engine = await settledLayoutEngine();
    expect(engine.engine).toBe('typescript');
    expect(engine.reason).toMatch(reason);
    expect(layoutEngineKey()).toBe(`${POSTEXT_VERSION}/4`);
  };

  it('is said without a request when there is no address or the canvas measures', async () => {
    configureLayoutEngine({ engine: 'native' });
    await failed(/sessionWasmUrl/);
    configureLayoutEngine({ engine: 'native', sessionWasmUrl: '/session.wasm', measure: 'canvas' });
    await failed(/measure=canvas/);
    expect(request).not.toHaveBeenCalled();
  });

  it('is said when the module is not there, is none, or speaks another protocol', async () => {
    request.mockImplementation(async () => new Response('', { status: 404 }));
    native();
    await failed(/HTTP 404/);
    request.mockImplementation(async () => new Response('<html>'));
    native();
    await failed(/./);
    request.mockImplementation(async () => new Response(MODULE));
    session.fails = 'speaks protocol 3';
    native();
    await failed(/speaks protocol 3/);
    session.fails = null;
    // Before any stored layout is taken for one of its own.
    session.lacks = 'placeInBook';
    native();
    await failed(/older than this package \(placeInBook\)/);
    session.lacks = '';
    // The next mount tries again.
    native();
    expect((await settledLayoutEngine()).engine).toBe('native');
  });

  it('is given up when its request is never answered', async () => {
    vi.useFakeTimers();
    let signal: AbortSignal | undefined;
    request.mockImplementation((_url, init) => { signal = init.signal; return new Promise(() => {}); });
    native();
    const settled = failed(/did not load in 30 s/);
    await vi.advanceTimersByTimeAsync(ENGINE_LOAD_LIMIT_MS);
    await settled;
    expect(signal!.aborted).toBe(true);
  });
});

it('can start the checkout editor before the optional worker module', async () => {
  configureLayoutEngine({ engine: 'native', sessionWasmUrl: '/optional.wasm', measure: 'harfbuzz' });
  expect(editorEngineReady()).toBe(true);
  await prepareEditorEngine();
  expect(layoutEngine()).toBeNull();
});
