// Optional setup for the frozen comparison only. The engine does not
// fetch fonts. Aim this at a new directory or a partial previous run.
import {strict as assert} from 'node:assert';
import {createHash} from 'node:crypto';
import {existsSync,mkdirSync,readFileSync,writeFileSync} from 'node:fs';
import {dirname,join,resolve} from 'node:path';
import {fileURLToPath} from 'node:url';

const [folder,...args]=process.argv.slice(2);
if(!folder||folder.startsWith('-')||args.some(a=>a!=='--verify-only'))
  throw Error('Usage: prepare-named.mjs FONT-DIRECTORY [--verify-only]');
const files=JSON.parse(readFileSync(new URL('./named-sources.json',import.meta.url)));
const profile=readFileSync(new URL('./named-faces.json',import.meta.url));
const sha=bytes=>createHash('sha256').update(bytes).digest('hex');
const pins=readFileSync(new URL('../baseline/composed/named.sha256',import.meta.url),'utf8');
assert.ok(pins.split('\n').some(line=>line.trim().split(/\s+/).join(' ')===sha(profile)+' named-faces.json'),
  'unrecognized font manifest');
const {faces}=JSON.parse(profile);
const cache=resolve(folder);
const cli=fileURLToPath(new URL('../../../packages/postext-cli/fonts/',import.meta.url));
assert.deepEqual(Object.keys(files).sort(),faces.filter(f=>f.origin==='cache').map(f=>f.file).sort());
const verify=(bytes,f)=>{
  assert.equal(bytes.length,f.bytes,f.file+' length');
  assert.equal(sha(bytes),f.sha256,f.file+' digest');
};
let downloaded=0;
for(const f of faces){
  const filename=join(f.origin==='cli'?cli:cache,f.file);
  if(existsSync(filename)||f.origin==='cli'||args.includes('--verify-only')){
    verify(readFileSync(filename),f);
    continue;
  }
  const url=new URL(files[f.file]);
  assert.equal(url.origin,'https://fonts.gstatic.com');
  assert.ok(url.pathname.startsWith('/s/')&&url.pathname.endsWith('.ttf'));
  const r=await fetch(url,{redirect:'error'});
  if(!r.ok)throw Error(f.file+' HTTP '+r.status);
  const bytes=new Uint8Array(await r.arrayBuffer());
  verify(bytes,f);
  mkdirSync(dirname(filename),{recursive:true});
  writeFileSync(filename,bytes,{flag:'wx'});
  downloaded++;
}
console.log(faces.length,'verified registrations,',downloaded,'files fetched');
