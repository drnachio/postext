// Maintenance check for the 1.x dictionary names. No package is needed
// while compiling the native engine, or while opening an IDML file.
import {strict as assert} from 'node:assert';
import {readFileSync,writeFileSync} from 'node:fs';
import {languageTag} from '../../../packages/postext-idml/dist/index.js';

const src=new URL('../../../packages/postext-idml/src/read/languages.ts',import.meta.url);
const dest=new URL('../../crates/engine/data/idml-languages.json',import.meta.url);
const pairs=[...readFileSync(src,'utf8').matchAll(/'([^'\n]+)':\s*'([^'\n]+)'/g)];
assert.ok(pairs.length>=70);
const rows={};
for(const [,name,tag] of pairs){
  assert.equal(languageTag(name),tag);
  assert.equal(languageTag('Language/$ID/'+name.replaceAll(':','%3a').replaceAll(' ','%20')),tag);
  assert.equal(rows[name],undefined);
  rows[name]=tag;
}
const text=JSON.stringify(rows,null,2)+'\n';
if(process.argv.includes('--create'))writeFileSync(dest,text,{flag:'wx'});
else assert.equal(readFileSync(dest,'utf8'),text);
console.log(pairs.length,'language names agree');
