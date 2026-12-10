// The page entry of the headless Sandbox check (#736): `pnpm cookbook
// sandbox` builds this file and `worker/layout.worker.ts` from the working
// tree and calls `window.__postextSandbox.layOutBundle` once per edition.

import './nodeGlobals.js';
import { layOutBundle, layOutState } from './layOutBundle.js';
import type { LaidOutBundle, LayOutBundleOptions } from './layOutBundle.js';

/** The hook the check calls, `window.__postextSandbox`. Typed here rather
 *  than by widening the global `Window`, which JSR does not publish. */
interface HeadlessWindow {
  __postextSandbox?: { layOutBundle: (bytes: Uint8Array, options: LayOutBundleOptions) => Promise<LaidOutBundle>; state: () => unknown };
}

(window as unknown as HeadlessWindow).__postextSandbox = { layOutBundle, state: layOutState };
