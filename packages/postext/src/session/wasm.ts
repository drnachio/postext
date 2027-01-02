// Only the application supplies executable modules. The normal packaged
// path keeps streaming its bundled files and does not copy or revalidate them.
export async function compileSessionSource(source: BufferSource | WebAssembly.Module): Promise<WebAssembly.Module> {
  if (source instanceof WebAssembly.Module) return source;
  // A Buffer or DataView may occupy just a slice of a shared allocation.
  // Validate and compile the same private snapshot, including in workers.
  const view = ArrayBuffer.isView(source)
    ? new Uint8Array(source.buffer, source.byteOffset, source.byteLength)
    : new Uint8Array(source);
  const bytes = new Uint8Array(view);
  if (!WebAssembly.validate(bytes)) throw new WebAssembly.CompileError('invalid Postext WebAssembly module');
  return WebAssembly.compile(bytes);
}

const functions = ['px_version', 'px_new', 'px_close', 'px_prepare', 'px_call', 'px_len', 'px_data'];

/** Check the interface before instantiation can run the module's start function.
 * The session itself has no imports. Only a paired writer can import from it. */
export function isSessionModule(module: WebAssembly.Module): boolean {
  if (WebAssembly.Module.imports(module).length !== 0) return false;
  const entries = WebAssembly.Module.exports(module);
  return entries.some(e => e.kind === 'memory' && e.name === 'memory')
    && functions.every(name => entries.some(e => e.kind === 'function' && e.name === name));
}
