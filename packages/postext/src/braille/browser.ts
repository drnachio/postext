// The synchronous text API can be the first call in a browser. Use the
// same instance as layout and leave the deferred print writers unloaded.
import { loadLayoutEngine } from '../knuthPlass/wasm/engine.js';
import { packagedLayout } from '../knuthPlass/wasm/target.js';

if (packagedLayout) await loadLayoutEngine();
export * from './index.js';
