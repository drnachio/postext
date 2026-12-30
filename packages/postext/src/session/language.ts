// Public language queries do not borrow the editor's active document. The
// WASM instance shares its immutable compiled tables across these handles.
import { readyLayoutEngine } from '../knuthPlass/wasm/engine.js';
import { SessionLibrary, type NativeSession } from './index.js';

const sessions = new WeakMap<WebAssembly.Instance, NativeSession>();

export function languageSession(instance: WebAssembly.Instance): NativeSession {
  let session = sessions.get(instance);
  if (!session) {
    session = new SessionLibrary(instance.exports).session();
    sessions.set(instance, session);
  }
  return session;
}

export function readyLanguageSession(): NativeSession {
  const instance = readyLayoutEngine();
  if (!instance) throw new Error('postext: await initLineBreaker() before synchronous language queries in a browser');
  return languageSession(instance);
}
