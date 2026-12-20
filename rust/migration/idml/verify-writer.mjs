// Check the public 1.x reader against pinned full model digests after Rust
// ZIP packing. Read-back and trace decoding are outside the writer timer.
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {asset,backend,encode,hash,id} from './controls.mjs';
const [packages,report]=process.argv.slice(2);
if(!report)throw Error('Usage: verify-writer.mjs NATIVE-DIRECTORY NATIVE-REPORT');
const native=JSON.parse(readFileSync(report));
assert.equal(native.backend,'rust');
const controls=['native','wasm'].map(k=>JSON.parse(readFileSync(new URL('../baseline/idml/reopen-'+k+'.json',import.meta.url))).fixtures);
const names=Object.keys(native.fixtures);
for(const control of controls)assert.deepEqual(names,Object.keys(control));
let stories=0,pages=0,paragraphs=0,bytes=0;
for(const name of names){
  const packed=new Uint8Array(readFileSync(join(packages,name+'.idml')));
  assert.equal(hash(packed),native.fixtures[name].sha256,name);
  const doc=id.readIdml(packed);
  const model=Buffer.from(encode(doc));
  for(const control of controls)assert.deepEqual(asset(model),control[name].model,name);
  bytes+=model.length;
  stories+=doc.stories.size;
  pages+=doc.spreads.reduce((n,s)=>n+s.pages.length,0);
  for(const story of doc.stories.values())paragraphs+=story.paragraphs.length;
}
console.log(JSON.stringify({backend,jobs:names.length,stories,pages,paragraphs,bytes}));
