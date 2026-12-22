// Differential replay of the Rust example without a WASI host or imports.
import {strict as assert} from 'node:assert';
import {createHash} from 'node:crypto';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
const compiled=new WebAssembly.Module(readFileSync(process.argv[2]));
assert.deepEqual(WebAssembly.Module.imports(compiled),[]);
const {memory,fixture_buffer,fixture_run,fixture_result,fixture_face}=new WebAssembly.Instance(compiled).exports;
const illustrated=process.argv.includes('--illustrated');
const panels=illustrated?6:process.argv.includes('--panel-paint')?5:process.argv.includes('--alternatives')?4:process.argv.includes('--lettered')?3:0;
if(panels||process.argv.some(a=>['--widths','--typeset','--glyphs'].includes(a))){
  const faces=JSON.parse(readFileSync(new URL(illustrated?'./sheet-faces.json':'./rank-faces.json',import.meta.url)));
  if(panels&&!illustrated)faces.push(...JSON.parse(readFileSync(new URL('./panel-faces.json',import.meta.url))));
  for(const face of faces){
    const info=Buffer.from(JSON.stringify(face));
    const data=readFileSync(illustrated?join(process.env.POSTEXT_SHEET_FONTS,face.path):new URL('../../../'+face.path,import.meta.url));
    assert.equal(createHash('sha256').update(data).digest('hex'),face.sha256);
    const at=fixture_buffer(info.length+data.length);
    assert(at);
    const view=new Uint8Array(memory.buffer,at,info.length+data.length);
    view.set(info);
    view.set(data,info.length);
    assert(fixture_face(info.length,panels||(process.argv.includes('--glyphs')?2:Number(process.argv.includes('--typeset')))),face.path);
  }
}
// Node readline also splits at U+2028 and U+2029, both legal inside
// a fixture string. Only LF separates records on the Rust side.
for(const line of readFileSync(0,'utf8').split('\n')){
  if(!line)continue;
  const bytes=Buffer.from(line);
  const at=fixture_buffer(bytes.length);
  assert(at);
  new Uint8Array(memory.buffer,at,bytes.length).set(bytes);
  const size=fixture_run(Number(process.argv.includes('--solve')));
  assert(size);
  console.log(Buffer.from(memory.buffer,fixture_result(),size).toString('utf8'));
}
