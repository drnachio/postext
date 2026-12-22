// Differential replay of the Rust example without a WASI host or imports.
import {strict as assert} from 'node:assert';
import {createHash} from 'node:crypto';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
const compiled=new WebAssembly.Module(readFileSync(process.argv[2]));
assert.deepEqual(WebAssembly.Module.imports(compiled),[]);
const {memory,fixture_buffer,fixture_run,fixture_result,fixture_face,fixture_display,fixture_growth}=new WebAssembly.Instance(compiled).exports;
const named=process.argv.includes('--named');
const illustrated=named||process.argv.includes('--illustrated');
const panels=illustrated?(process.argv.includes('--drawing')?7:6):process.argv.includes('--panel-paint')?5:process.argv.includes('--alternatives')?4:process.argv.includes('--lettered')?3:0;
if(panels||process.argv.some(a=>['--widths','--typeset','--glyphs'].includes(a))){
  const faces=named?JSON.parse(readFileSync(new URL('../composed/named-faces.json',import.meta.url))).faces:
    JSON.parse(readFileSync(new URL(illustrated?'./sheet-faces.json':'./rank-faces.json',import.meta.url)));
  if(panels&&!illustrated)faces.push(...JSON.parse(readFileSync(new URL('./panel-faces.json',import.meta.url))));
  for(const face of faces){
    const info=Buffer.from(JSON.stringify(face));
    const data=readFileSync(named
      ? (face.origin==='cli'?new URL('../../../packages/postext-cli/fonts/'+face.file,import.meta.url):join(process.env.POSTEXT_NAMED_FONTS,face.file))
      : illustrated?join(process.env.POSTEXT_SHEET_FONTS,face.path):new URL('../../../'+face.path,import.meta.url));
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
  const record=Buffer.from(memory.buffer,fixture_result(),size).toString('utf8');
  if(process.argv.includes('--bench-growth')||process.argv.includes('--bench-book')){
    assert.equal(panels,6);
    const states=JSON.parse(record).control;
    const [normal,edited]=states.map(s=>s.pages.length);
    assert(normal && edited);
    const ms={compose:[],edit:[]};
    for(const [label,op,pages] of [['compose',0,normal],['edit',2,edited]]){
      for(let i=-5;i<101;i++){
        if(op===2)assert.equal(fixture_growth(1),normal);
        const t=process.hrtime.bigint();
        const n=fixture_growth(op);
        const ns=process.hrtime.bigint()-t;
        assert.equal(n,pages);
        if(i>=0)ms[label].push(Number(ns)/1e6);
      }
    }
    assert(record.endsWith('}'));
    console.log(record.slice(0,-1)+',"ms":'+JSON.stringify(ms)+'}');
    continue;
  }
  if(!process.argv.includes('--bench-display')){
    console.log(record);
    continue;
  }
  assert.equal(panels,7);
  const object=JSON.parse(record);
  const expected=object.control.count;
  assert(expected>0);
  for(let i=0;i<5;i++)assert.equal(fixture_display(),expected);
  object.display=[];
  for(let i=0;i<101;i++){
    const t=process.hrtime.bigint();
    const n=fixture_display();
    const ns=process.hrtime.bigint()-t;
    assert.equal(n,expected);
    object.display.push(Number(ns)/1e6);
  }
  // Preserve the module's spelling of numeric coordinates. JSON.stringify
  // would turn an integral double back into an integer in the evidence.
  assert(record.endsWith('}'));
  console.log(record.slice(0,-1)+',"display":'+JSON.stringify(object.display)+'}');
}
