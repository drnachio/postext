// Compare at the actual consumer boundary, including the Map-backed
// records that would disappear in JSON.stringify(model).
import assert from 'node:assert/strict';
import {readFileSync, writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
import {isDeepStrictEqual} from 'node:util';

const require=createRequire(new URL('../../packages/postext-cli/package.json',import.meta.url));
const word=await import(pathToFileURL(require.resolve('postext/word')).href);
const [host,native,output]=process.argv.slice(2).filter(s=>!s.startsWith('--'));
const flowOnly=process.argv.includes('--flow');
const report=process.argv.includes('--report');
const cases=readFileSync(join(host,'cases.ndjson'),'utf8').trim().split('\n').map(s=>JSON.parse(s));
const summary={cases:0,roundtrips:0,differences:{}};
function plain(v){
  if(v instanceof Map)return Object.fromEntries([...v].map(([k,x])=>[k,plain(x)]));
  if(Array.isArray(v))return v.map(plain);
  if(v instanceof Uint8Array)return Buffer.from(v).toString('base64');
  if(v && typeof v==='object')return Object.fromEntries(Object.entries(v).filter(([,x])=>x!==undefined).map(([k,x])=>[k,plain(x)]));
  return v;
}
function read(dir,input){
  const bytes=new Uint8Array(readFileSync(join(dir,input.id+'.docx')));
  const model=word.readDocx(bytes);
  const edits=word.applyDocxEdits(bytes,{chapters:input.chapters});
  return plain({model,edits});
}
function diff(id,field,expected,actual){
  if(isDeepStrictEqual(expected,actual))return;
  summary.differences[field]=(summary.differences[field]??0)+1;
  let path=field;
  while(expected && actual && typeof expected==='object' && typeof actual==='object'){
    const k=Object.keys({...expected,...actual}).find(k=>!isDeepStrictEqual(expected[k],actual[k]));
    if(k===undefined)break;
    path+='.'+k;
    expected=expected[k];
    actual=actual[k];
  }
  console.log(JSON.stringify({id,field,path,expected,actual}));
}
for(const input of cases){
  if(flowOnly && input.variant==='facsimile')continue;
  const a=read(host,input),b=read(native,input);
  if(output)writeFileSync(join(output,input.id+'.json'),JSON.stringify(b)+'\n');
  diff(input.id,'edits',a.edits,b.edits);
  for(const key of new Set([...Object.keys(a.model),...Object.keys(b.model)]))
    diff(input.id,key,a.model[key],b.model[key]);
  const expected=input.expected??input.chapters;
  assert.deepEqual(a.edits.chapters,expected,input.id+' control');
  if(isDeepStrictEqual(b.edits.chapters,expected))summary.roundtrips++;
  if(report)console.log(JSON.stringify({id:input.id,blocks:b.model.blocks.length,
    styles:Object.keys(b.model.styles).length,edits:b.edits.edits,matching:isDeepStrictEqual(a,b)}));
  summary.cases++;
}
assert(summary.cases>0);
console.error(JSON.stringify(summary));
if(Object.keys(summary.differences).length||summary.cases!==summary.roundtrips)process.exitCode=1;
