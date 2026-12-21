// The benchmark uses exactly the item packing and rule projection used
// in the browser. Bun can read the source directly. Node replays from
// an unbundled TypeScript build (see rust/README.md).
export async function loadLineBreaker(bytes, { single = false, abi } = {}) {
  const { wasmBreaker } = abi ?? await import('../../../../packages/postext/src/knuthPlass/wasm/abi.ts');
  const { instance } = await WebAssembly.instantiate(bytes, {});
  return wasmBreaker(instance, single);
}
