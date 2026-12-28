// The nine stories that the IDML fixtures give when they are imported as fixed
// pages, as one file of cases for `reference.mjs` and
// `examples/document_tree.rs`. They ask for faces that belong to InDesign or
// to a system, so each family is replaced by EB Garamond, which both engines
// have. The rest of the import is as it is.
//   node idml-cases.mjs OUT [--scripts]
// With `--scripts` the Arabic and the Japanese family are replaced by pinned
// faces that have their letters, for the pictures of `../page-images.py`.
// `idml-sample.json` keeps with them what both engines agree on, all the lines
// among it. To write it again, with the nine keys of OUT as KEY:
//   POSTEXT_ENGINE=native node reference.mjs OUT REFERENCE
//   document_tree OUT NATIVE
//   python3 sample.py REFERENCE NATIVE 0 OUT KEY... > idml-sample.json
import {strict as assert} from 'node:assert';
import {createHash} from 'node:crypto';
import {readFileSync,writeFileSync} from 'node:fs';
const root=new URL('../../../',import.meta.url);
const idml=await import(new URL('packages/postext-idml/dist/index.js',root));
const {fixtures}=JSON.parse(readFileSync(new URL('../baseline/idml/read-wasm.json',import.meta.url)));
const families=new Set(JSON.parse(readFileSync(new URL('../composed/bound-families.json',import.meta.url))));
const scripts=process.argv.includes('--scripts')?{'Geeza Pro':'Noto Naskh Arabic','Hiragino Mincho ProN':'Noto Serif JP'}:{};
const cases=[];
for(const [name,{source,sha256}] of Object.entries(fixtures)){
  const bytes=new Uint8Array(readFileSync(new URL(source,root)));
  assert.equal(createHash('sha256').update(bytes).digest('hex'),sha256);
  const {config,chapters,resources}=idml.idmlToPostext(idml.readIdml(bytes),{layout:'pages'});
  const plain=JSON.parse(JSON.stringify({config,resources:resources.map(({createdAt,updatedAt,...r})=>r)}),
    (key,value)=>/fontFamily$/i.test(key)&&families.has(value)?scripts[value]??'EB Garamond':value);
  for(const [i,{markdown}] of chapters.entries())cases.push({key:`idml-${name}-${i}`,markdown,...plain});
}
assert.equal(cases.length,9);
writeFileSync(process.argv[2],JSON.stringify({cases}));
console.log(cases.length,'cases');
