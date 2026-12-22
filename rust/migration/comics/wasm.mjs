// Differential replay of the Rust example without a WASI host or imports.
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';
const compiled=new WebAssembly.Module(readFileSync(process.argv[2]));
assert.deepEqual(WebAssembly.Module.imports(compiled),[]);
const {memory,fixture_buffer,fixture_run,fixture_result}=new WebAssembly.Instance(compiled).exports;
// Node readline also splits at U+2028 and U+2029, both legal inside
// a fixture string. Only LF separates records on the Rust side.
for(const line of readFileSync(0,'utf8').split('\n')){
  if(!line)continue;
  const bytes=Buffer.from(line);
  const at=fixture_buffer(bytes.length);
  assert(at);
  new Uint8Array(memory.buffer,at,bytes.length).set(bytes);
  const size=fixture_run();
  assert(size);
  console.log(Buffer.from(memory.buffer,fixture_result(),size).toString('utf8'));
}
