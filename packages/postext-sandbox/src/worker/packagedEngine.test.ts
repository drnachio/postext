import { beforeEach, expect, it, vi } from 'vitest';

const distribution = vi.hoisted(() => ({ id: 'a1234567', load: vi.fn() }));
vi.mock('postext/worker', async original => ({
  ...await original<object>(),
  packagedLayoutId: distribution.id,
  packagedLayoutModule: distribution.load,
}));

import { adoptLayoutEngine, configureLayoutEngine, editorEngineReady, layoutEngine, prepareEditorEngine, settledLayoutEngine } from './layoutEngine.js';
import { serviceEngine } from './LayoutService/engine.js';
import { layoutEngineKey, takesRecordsOf } from '../book/layoutKeys.js';

const wasm = new WebAssembly.Module(new Uint8Array([0, 97, 115, 109, 1, 0, 0, 0]));

beforeEach(() => {
  adoptLayoutEngine();
  distribution.load.mockReset().mockResolvedValue(wasm);
});

it('loads one native module on demand even if the host requests the checkout engine', async () => {
  configureLayoutEngine({ engine: 'typescript', measure: 'canvas' });
  expect(layoutEngine()).toEqual({ engine: 'native', id: distribution.id });
  expect(layoutEngineKey()).toContain('/native-' + distribution.id);
  expect(distribution.load).not.toHaveBeenCalled();
  const send = vi.fn(async () => ({ engine: 'native' as const }));
  const service = serviceEngine(send);
  const [picked] = await Promise.all([settledLayoutEngine(), service.ready(), service.ready()]);
  expect(picked.module).toBe(wasm);
  expect(send).toHaveBeenCalledExactlyOnceWith(wasm);
  expect(distribution.load).toHaveBeenCalledOnce();
  expect(await takesRecordsOf(layoutEngineKey().replace(distribution.id, 'stale'))).toBe(false);
  expect(await takesRecordsOf(layoutEngineKey())).toBe(true);
});

it('accepts a compiled module only from the same package and retries a failed network request', async () => {
  adoptLayoutEngine({ engine: 'native', id: 'stale', module: wasm });
  expect(layoutEngine()?.module).toBeUndefined();
  distribution.load.mockRejectedValueOnce(new TypeError('aborted'));
  expect(await settledLayoutEngine()).toEqual({ engine: 'native', id: distribution.id });
  expect((await settledLayoutEngine()).module).toBe(wasm);
  expect(distribution.load).toHaveBeenCalledTimes(2);
  adoptLayoutEngine({ engine: 'native', id: distribution.id, module: wasm });
  expect((await settledLayoutEngine()).module).toBe(wasm);
  expect(distribution.load).toHaveBeenCalledTimes(2);
});

it('holds the initial chapter until synchronous language queries can use the engine', async () => {
  let complete!: (wasm: WebAssembly.Module) => void;
  distribution.load.mockReturnValueOnce(new Promise<WebAssembly.Module>(resolve => { complete = resolve; }));
  const editor = prepareEditorEngine();
  const worker = settledLayoutEngine();
  const remount = prepareEditorEngine();
  expect(layoutEngine()?.id).toBe(distribution.id);
  expect(editorEngineReady()).toBe(false);
  expect(distribution.load).toHaveBeenCalledOnce();
  complete(wasm);
  await Promise.all([editor, remount]);
  expect(editorEngineReady()).toBe(true);
  expect((await worker).module).toBe(wasm);
  await prepareEditorEngine();
  expect(distribution.load).toHaveBeenCalledOnce();
});

it('reports startup failure to the editor and permits a retry', async () => {
  distribution.load.mockRejectedValueOnce(new TypeError('aborted'));
  await expect(prepareEditorEngine()).rejects.toThrow('aborted');
  expect(editorEngineReady()).toBe(false);
  await prepareEditorEngine();
  expect(editorEngineReady()).toBe(true);
  expect(distribution.load).toHaveBeenCalledTimes(2);
});
