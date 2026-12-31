import { encodeCompactVdt } from '../../vdt/compact.js';
import { SessionLibrary, SESSION_PROTOCOL } from '../../session/index.js';
import type { SessionABI } from '../../session/index.js';
import type { VDTDocument } from '../../vdt.js';

/** A session module that keeps the requests and answers with `reply`. */
export function recorder(reply: (op: string) => unknown) {
  const memory = new WebAssembly.Memory({ initial: 4 });
  const calls: { op: string; payload: string; [key: string]: unknown }[] = [];
  let size = 0;
  let out: Uint8Array = new Uint8Array();
  const api: SessionABI = {
    memory,
    px_version: () => SESSION_PROTOCOL,
    px_new: () => 1,
    px_close: () => 1,
    px_prepare(_, bytes) { size = bytes; return 8; },
    px_call(_, header) {
      const input = new Uint8Array(memory.buffer, 8, size);
      const decoder = new TextDecoder();
      const command = JSON.parse(decoder.decode(input.slice(0, header))) as { op: string };
      calls.push({ ...command, payload: decoder.decode(input.slice(header)) });
      let answer: unknown;
      try {
        answer = reply(command.op);
      } catch (err) {
        if (err instanceof WebAssembly.RuntimeError) throw err;
        out = new TextEncoder().encode(JSON.stringify({ code: 'layout', message: (err as Error).message }));
        input.set(out);
        return 2;
      }
      out = answer instanceof Uint8Array ? answer : new TextEncoder().encode(JSON.stringify(answer ?? null));
      new Uint8Array(memory.buffer, 8, out.length).set(out);
      return answer instanceof Uint8Array ? 1 : 0;
    },
    px_len: () => out.length,
    px_data: () => 8,
  };
  return { library: new SessionLibrary(api), calls, ops: () => calls.map((c) => c.op) };
}

export const tree = encodeCompactVdt({ pages: [], metadata: { title: 'T' } } as unknown as VDTDocument);
/** What a session answers that takes everything. */
export const answers = (op: string): unknown => ({
  capabilities: {},
  open: { revision: 0 },
  compose: { revision: 0 },
  edit: { revision: 1, reflow: 'paragraph', damage: [{ page: 0, bounds: [0, 0, 80, 16], block: [0, 0] }] },
  diagnostics: [],
  documentTree: tree,
  treeChanges: tree,
} as Record<string, unknown>)[op];
