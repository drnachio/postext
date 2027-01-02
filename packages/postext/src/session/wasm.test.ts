import { describe, expect, it, vi } from 'vitest';
import { SessionLibrary } from './index.js';
import { compileSessionSource } from './wasm.js';

const empty = new Uint8Array([0, 0x61, 0x73, 0x6d, 1, 0, 0, 0]);

describe('application-supplied session modules', () => {
  it('uses only the selected bytes of an offset view and owns that snapshot', async () => {
    const storage = new Uint8Array([19, ...empty, 23]);
    const compile = vi.spyOn(WebAssembly, 'compile');
    try {
      const loading = compileSessionSource(new DataView(storage.buffer, 1, empty.length));
      storage.fill(0);
      expect(await loading).toBeInstanceOf(WebAssembly.Module);
      expect(compile.mock.calls[0]![0]).toEqual(empty);
    } finally {
      compile.mockRestore();
    }
  });

  it('rejects invalid bytes before compilation', async () => {
    const compile = vi.spyOn(WebAssembly, 'compile');
    try {
      await expect(SessionLibrary.fromWasm(empty.slice(1))).rejects.toBeInstanceOf(WebAssembly.CompileError);
      expect(compile).not.toHaveBeenCalled();
    } finally {
      compile.mockRestore();
    }
  });

  it('checks both bytes and precompiled modules before instantiation', async () => {
    // (module (import "env" "memory" (memory 1)))
    const imports = new Uint8Array([...empty, 2, 15, 1, 3, 101, 110, 118, 6, 109, 101, 109, 111, 114, 121, 2, 0, 1]);
    const instantiate = vi.spyOn(WebAssembly, 'instantiate');
    try {
      for (const bytes of [empty, imports]) {
        const module = await WebAssembly.compile(bytes);
        for (const source of [bytes, module]) {
          await expect(SessionLibrary.fromWasm(source)).rejects.toMatchObject({ code: 'version' });
        }
      }
      expect(instantiate).not.toHaveBeenCalled();
    } finally {
      instantiate.mockRestore();
    }
  });
});
