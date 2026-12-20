// Pin both the editable report and the exact virtual files planned by
// the 1.x publisher. Each case must reproduce a pre-existing control.
import {strict as assert} from 'node:assert';
import {mkdirSync,readFileSync,writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {pathToFileURL} from 'node:url';
import {asset,backend,encode,hash,id,initMs,require,root} from './controls.mjs';
const {unzipSync}=require('fflate');
const {createBundle}=await import(pathToFileURL(require.resolve('postext/bundle')));
const [folder,dest,...flags]=process.argv.slice(2);
if(!dest)throw Error('Usage: books.mjs ARCHIVE-CONTROLS NEW-DIRECTORY [--smoke]');
mkdirSync(dest);
const iterations=flags.includes('--smoke')?2:101;
const baseline=kind=>JSON.parse(readFileSync(new URL('../baseline/idml/'+kind+'-'+backend+'.json',import.meta.url)));
const bytes=name=>new Uint8Array(readFileSync(new URL(name,root)));
const fixtures={};
const photos=new Map(['sea.png','lamp.png'].map(name=>[name,bytes('packages/postext-idml/corpus/pictures/'+name)]));
const policies={auto:{},flow:{layout:'flow'},pages:{layout:'pages'},review:{
  linkBytes:link=>photos.get(link.name),conditions:'all',hiddenLayers:'include',hiddenObjects:'include',
  pasteboard:'include',nonPrinting:'include',trackedChanges:'reject',masterItems:true,
}};
async function control(key,model,options,expected){
  const imported=id.idmlToPostext(model,options);
  const text=encode(imported);
  assert.equal(hash(text),expected.sha256,key+' changed the imported document');
  const input={...id.importBundleInput(imported),mtime:new Date(1980,0,1)};
  const samples=[];
  let created,first;
  for(let i=0;i<iterations;i++){
    const t=performance.now();
    created=await createBundle(input);
    samples.push(+(performance.now()-t).toFixed(6));
    first??=created.bytes;
    assert.deepEqual(created.bytes,first);
  }
  assert.equal(encode(imported),text,key+' changed when saved');
  const files=unzipSync(created.bytes);
  const manifest=JSON.parse(new TextDecoder().decode(files['preset.json']));
  delete files['preset.json'];
  const output=encode({manifest,warnings:created.warnings,files});
  writeFileSync(join(dest,key+'.json'),output);
  fixtures[key]={import:hash(text),output:hash(output),members:Object.keys(files).length+1,
    size:created.bytes.length,chapters:manifest.chapters.length,samples};
}
for(const [name,source] of Object.entries(baseline('read').fixtures)){
  const data=bytes(source.source);
  assert.equal(hash(data),source.sha256);
  const model=id.readIdml(data);
  for(const [key,policy] of Object.entries(policies)){
    await control(name+'.'+key,model,policy,source.sections[key]);
  }
  console.error(backend,name);
}
const delivery=baseline('archive');
const zip=new Uint8Array(readFileSync(join(folder,'shop.zip')));
assert.equal(hash(zip),delivery.input.sha256);
const archive=id.openIdmlArchive(zip);
for(const [i,path] of archive.documents.entries()){
  const key='doc'+i;
  const policy={fontFiles:archive.fontFiles(),linkBytes:link=>archive.linkBytes(link,path)};
  await control(key,id.readIdml(archive.document(path)),policy,delivery.sections[key]);
}
console.log(JSON.stringify({backend,runtime:process.version,iterations,initMs,fixtures,peakKiB:process.resourceUsage().maxRSS}));
