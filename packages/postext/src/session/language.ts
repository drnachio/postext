// Public language queries do not borrow the editor's active document. The
// WASM instance shares its immutable compiled tables across these handles.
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
