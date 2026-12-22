// Differential replay of the Rust example without a WASI host or imports.
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';
import {createInterface} from 'node:readline';
const compiled=new WebAssembly.Module(readFileSync(process.argv[2]));
assert.deepEqual(WebAssembly.Module.imports(compiled),[]);
const {memory,fixture_buffer,fixture_run,fixture_result}=new WebAssembly.Instance(compiled).exports;
for await(const line of createInterface({input:process.stdin,crlfDelay:Infinity})){
  const bytes=Buffer.from(line);
  const at=fixture_buffer(bytes.length);
  assert(at);
  new Uint8Array(memory.buffer,at,bytes.length).set(bytes);
  const size=fixture_run();
  assert(size);
  console.log(Buffer.from(memory.buffer,fixture_result(),size).toString('utf8'));
}
