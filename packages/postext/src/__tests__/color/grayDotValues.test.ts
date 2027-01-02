import { expect, it, vi } from 'vitest';
import { grayDotValues } from '../../color/wasmLut.js';
import { loadLayoutEngine, readyWasmInstance, setEnginePreference } from '../../knuthPlass/wasm/engine.js';

// An earlier N-API build has a line breaker but predates cl_gray_dot_value.
vi.mock(import('../../knuthPlass/wasm/nativeLoader.js'), async original => ({
  ...await original(),
  tryLoadNativeEngine: () => ({ exports: { lb_new: () => 1 } }),
}));

it('uses the checkout WASM for a missing colour kernel without replacing the addon (#2881)', async () => {
  setEnginePreference('native');
  const addon = readyWasmInstance();
  expect(addon).not.toBeNull();
  expect(addon?.exports.cl_gray_dot_value).toBeUndefined();
  const ramp = [0, 0.1, 0.55, 1];
  const [neutral, gain] = await Promise.all([grayDotValues(ramp, 0.1, 0), grayDotValues(ramp, 0.1, 40)]);
  expect(neutral).toEqual(new Uint8Array([0, 0, 128, 255]));
  expect(gain[1]).toBe(0);
  expect(gain[2]).toBeGreaterThan(neutral[2]!);
  expect(gain[3]).toBe(255);
  expect(readyWasmInstance()).toBe(addon);
  await expect(loadLayoutEngine()).rejects.toThrow('layout module unavailable');
});
