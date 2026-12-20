// Measure the shipped WASM ABI directly. No implicit JS unzip fallback.
// Use fresh memories per cold sample and a separate retained instance
// for input staging, verified decoding and a copied output manifest.
import {strict as assert} from 'node:assert';
import {createHash} from 'node:crypto';
import {readFileSync} from 'node:fs';
import {inflateRawSync} from 'node:zlib';
const [source,generated]=process.argv.slice(2);
const bytes=readFileSync(source);
const baseline=JSON.parse(readFileSync(new URL('../baseline/idml/archive-wasm.json',import.meta.url)));
const digest=x=>createHash('sha256').update(x).digest('hex');
assert.equal(digest(bytes),baseline.input.sha256);
const body=readFileSync(generated,'utf8').match(/LINEBREAK_WASM_BASE64: string = '([^']+)'/)[1];
const compressed=Buffer.from(body,'base64');
const raw=inflateRawSync(compressed);
const module=new WebAssembly.Module(raw);
const count=101,samples={};
const time=(name,f)=>{
  const t=performance.now(),value=f();
  (samples[name]??=[]).push(+(performance.now()-t).toFixed(6));
  return value;
};
const create=()=>new WebAssembly.Instance(module,{}).exports;
const stage=exp=>{
  const address=exp.cmp_in_buf(bytes.length);
  new Uint8Array(exp.memory.buffer,address,bytes.length).set(bytes);
};
const decode=exp=>exp.cmp_unzip(bytes.length,2**20);
const output=exp=>new Uint8Array(exp.memory.buffer,exp.cmp_out_ptr(),exp.cmp_out_len()).slice();
const session=create();
let reference;
for(let i=0;i<count;i++){
  const fresh=create();
  stage(fresh);
  assert.ok(time('firstDecode',()=>decode(fresh)));
  time('input',()=>stage(session));
  assert.ok(time('decode',()=>decode(session)));
  const result=time('output',()=>output(session));
  reference??=result;
  assert.deepEqual(result,reference);
  assert.deepEqual(output(fresh),reference);
}
assert.equal(new DataView(reference.buffer).getUint32(0,true),15);
console.log(JSON.stringify({runtime:process.version,iterations:count,source:digest(bytes),
  compressed:compressed.length,raw:raw.length,packed:{length:reference.length,sha256:digest(reference)},
  pages:session.memory.buffer.byteLength/65536,samples}));
