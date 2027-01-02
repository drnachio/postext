import { compileSessionSource } from '../session/wasm.js';
import type { SessionWasm } from './client.js';
import type { RequestMessage } from './protocol.js';

type EngineRequest = Extract<RequestMessage, { kind: 'useEngine' }>;

/** Custom engines are loaded in the application's context, where the
 * application selects the URL and the page's security policy applies. */
async function applicationModule(source: string | URL | ArrayBuffer, signal: AbortSignal, base?: string): Promise<WebAssembly.Module> {
  if (source instanceof ArrayBuffer) return compileSessionSource(source);
  const url = new URL(String(source), base);
  const response = await fetch(url.href, { signal });
  if (!response.ok) throw new Error(`${url.href}: HTTP ${response.status}`);
  return compileSessionSource(await response.arrayBuffer());
}

/** Post the request synchronously so builds, cancellations and font
 * transfers keep their order even while a URL is loading. The installed
 * engine and modules already compiled by the host need no extra port. */
export function sendEngineRequest(
  send: (msg: RequestMessage, transfer?: Transferable[]) => void,
  request: Omit<EngineRequest, 'sessionWasm'>,
  source: SessionWasm | undefined,
  signal: AbortSignal,
  base?: string,
): void {
  if (request.engine !== 'native' || source === undefined) return send(request);
  if (source instanceof WebAssembly.Module) return send({ ...request, sessionWasm: source });
  const { port1, port2 } = new MessageChannel();
  try {
    send({ ...request, sessionWasm: port2 }, [port2]);
  } catch (error) {
    port1.close();
    port2.close();
    throw error;
  }
  void applicationModule(source, signal, base)
    .then(module => port1.postMessage(module))
    .catch((error: unknown) => port1.postMessage(error instanceof Error ? error.message : String(error)))
    .finally(() => port1.close());
}
