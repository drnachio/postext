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
// Check the added attributes before comparing all remaining fields
// with the pinned 1.x model. Keep the actual byte count for the report.
function arabicReflow(model) {
  const snapshot = JSON.parse(model);
  const body = new Map(snapshot.styles.paragraph).get('ParagraphStyle/Body').attrs;
  assert.equal(body.FirstLineIndent, '12');
  delete body.FirstLineIndent;
  const stories = new Map(snapshot.stories);
  for (const id of ['u100', 'u102', 'u104', 'u109']) {
    const story = stories.get(id);
    assert.equal(story.direction, 'rtl');
    const { attrs } = story.paragraphs[0];
    assert.equal(attrs.ParagraphDirection, 'RightToLeftDirection');
    assert.equal(attrs.Composer, '$ID/HL Single Optyca');
    delete attrs.ParagraphDirection;
    delete attrs.Composer;
    if (id === 'u104') {
      assert.equal(attrs.FirstLineIndent, '103.2252');
      delete attrs.FirstLineIndent;
    }
  }
  return Buffer.from(encode(snapshot));
}

let stories=0,pages=0,paragraphs=0,bytes=0;
for(const name of names){
  const packed=new Uint8Array(readFileSync(join(packages,name+'.idml')));
  assert.equal(hash(packed),native.fixtures[name].sha256,name);
  const doc=id.readIdml(packed);
  const model=Buffer.from(encode(doc));
  const verified = native.checkRtl && name === 'arabic-reflow' ? arabicReflow(model) : model;
  for(const control of controls)assert.deepEqual(asset(verified),control[name].model,name);
  bytes+=model.length;
  stories+=doc.stories.size;
  pages+=doc.spreads.reduce((n,s)=>n+s.pages.length,0);
  for(const story of doc.stories.values())paragraphs+=story.paragraphs.length;
}
console.log(JSON.stringify({backend,jobs:names.length,stories,pages,paragraphs,bytes}));
