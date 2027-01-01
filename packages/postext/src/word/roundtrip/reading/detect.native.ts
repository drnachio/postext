// Check the same export identity as the reader before offering to
// apply changes or recover a missing map. Neither test throws.
import { readyLayoutEngine } from '../../../knuthPlass/wasm/engine.js';
import { SessionLibrary } from '../../../session/index.js';

function status(bytes: Uint8Array) {
  try {
    const instance = readyLayoutEngine();
    if (!instance) return undefined;
    const session = new SessionLibrary(instance.exports).session();
    try {
      return session.request<'embedded' | 'lost' | 'absent'>('wordReviewStatus', {}, bytes);
    } finally {
      session.close();
    }
  } catch {
    return undefined;
  }
}

/** Whether a Word file still carries its own Postext review map. */
export function isExportedDocx(bytes: Uint8Array): boolean {
  return status(bytes) === 'embedded';
}

/** Whether a Postext property or bookmark survives without its map. */
export function exportMapLost(bytes: Uint8Array): boolean {
  return status(bytes) === 'lost';
}
