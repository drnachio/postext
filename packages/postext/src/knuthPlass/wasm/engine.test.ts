import { afterEach, expect, it, vi } from 'vitest';

// The checkout's small kernel is sufficient to exercise instance identity.
vi.mock('./target.js', () => ({ packagedLayout: true, packagedLayoutId: 'local' }));

afterEach(() => {
  vi.restoreAllMocks();
  vi.resetModules();
});

it('keeps a module supplied to a worker separate from the asset it can share', async () => {
  const source = await import('./source.js');
  const supplied = source.compileSync()!;
  const compile = vi.spyOn(source, 'compile');
  const engine = await import('./engine.js');
  const active = await engine.loadLayoutEngine(supplied);
  expect(active.module).toBe(supplied);
  expect(compile).not.toHaveBeenCalled();
  const [a, b] = await Promise.all([engine.layoutModuleForWorker(), engine.layoutModuleForWorker()]);
  expect(a).toBe(b);
  expect(a).not.toBe(supplied);
  expect(compile).toHaveBeenCalledTimes(1);
  expect(engine.readyLayoutEngine()).toBe(active.instance);
});

it('reuses a synchronously loaded package without compiling twice', async () => {
  const source = await import('./source.js');
  const asyncCompile = vi.spyOn(source, 'compile');
  const engine = await import('./engine.js');
  const instance = engine.readyLayoutEngine();
  expect(instance).toBeInstanceOf(WebAssembly.Instance);
  expect(await engine.layoutModuleForWorker()).toBe((await engine.loadLayoutEngine()).module);
  expect(engine.readyLayoutEngine()).toBe(instance);
  expect(asyncCompile).not.toHaveBeenCalled();
});

it('retries a failed download and shares the successful compilation with the editor', async () => {
  const source = await import('./source.js');
  const compile = vi.spyOn(source, 'compile').mockRejectedValueOnce(new TypeError('network'));
  const engine = await import('./engine.js');
  await expect(engine.layoutModuleForWorker()).rejects.toThrow('network');
  const module = await engine.layoutModuleForWorker();
  expect(engine.readyLayoutEngine()).toBeInstanceOf(WebAssembly.Instance);
  expect(module).toBe((await engine.loadLayoutEngine()).module);
  expect(compile).toHaveBeenCalledTimes(2);
});
