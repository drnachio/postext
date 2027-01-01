// The synchronous Word review API can be the first call in a browser.
// Compile the shared module on import, where asynchronous loading is legal.
import { loadLayoutEngine } from '../knuthPlass/wasm/engine.js';
import { packagedLayout } from '../knuthPlass/wasm/target.js';

if (packagedLayout) await loadLayoutEngine();
export * from './index.js';
