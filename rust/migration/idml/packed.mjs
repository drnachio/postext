// Feed the original IDML results back to the unchanged public 1.x writer.
// Verify all source and blob pins before emitting new project controls.
import {strict as assert} from 'node:assert';
import {mkdirSync,readFileSync,writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {pathToFileURL} from 'node:url';
import {asset,backend,encode,hash,id,require} from './controls.mjs';
const {unzipSync}=require('fflate');
const {createBundle}=await import(pathToFileURL(require.resolve('postext/bundle')));
const [folder,dest]=process.argv.slice(2);
if(!dest)throw Error('Usage: packed.mjs CAPTURE NEW-DIRECTORY');
const baseline=new URL('../baseline/idml/',import.meta.url);
const pins=JSON.parse(readFileSync(new URL('import-traces.json',baseline)));
const checks={};
mkdirSync(dest);
for(const [key,fingerprint] of Object.entries(pins)){
  const bytes=readFileSync(join(folder,key+'.json'));
  assert.equal(hash(bytes),fingerprint,key);
  const {result}=JSON.parse(bytes);
  const files=new Map();
  for(const [name,ref] of result.files){
    const data=new Uint8Array(readFileSync(join(folder,ref.sha256+'.bin')));
    assert.deepEqual(asset(data),ref);
    files.set(name,data);
  }
  const input={...id.importBundleInput({...result,files}),mtime:new Date(1980,0,1)};
  const bundle=await createBundle(input);
  const entries=unzipSync(bundle.bytes);
  const manifest=JSON.parse(new TextDecoder().decode(entries['preset.json']));
  delete entries['preset.json'];
  const output=encode({manifest,warnings:bundle.warnings,files:entries});
  checks[key]=hash(output);
  writeFileSync(join(dest,key+'.json'),output,{flag:'wx'});
}
console.error(backend,Object.keys(checks).length,'projects');
console.log(JSON.stringify(checks,null,2));
