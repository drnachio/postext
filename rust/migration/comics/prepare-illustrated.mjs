// Test-only font preparation. The engine never invokes this loader.
import {strict as assert} from 'node:assert';
import {createHash} from 'node:crypto';
import {existsSync,mkdirSync,readFileSync,writeFileSync} from 'node:fs';
import {dirname,join} from 'node:path';

const [root,flag,...other]=process.argv.slice(2);
if(!root||root.startsWith('-')||(flag!==undefined&&flag!=='--verify-only')||other.length){
  throw Error('Usage: prepare-illustrated.mjs FONT-DIRECTORY [--verify-only]');
}
const files=JSON.parse(readFileSync(new URL('./sheet-faces.json',import.meta.url)));
let total=0;
for(const face of files){
  assert.match(face.path,/^[a-z0-9-]+\/[1-9]00-(normal|italic)\.ttf$/);
  const target=join(root,face.path);
  const verify=data=>{
    assert.equal(data.length,face.bytes,face.path);
    assert.equal(createHash('sha256').update(data).digest('hex'),face.sha256,face.path);
  };
  if(flag||existsSync(target)){
    verify(readFileSync(target));
  }else{
    const url=new URL(face.url);
    assert.equal(url.origin,'https://fonts.gstatic.com');
    assert.match(url.pathname,/^\/s\/[-A-Za-z0-9_]+\/v[0-9]+\/[-A-Za-z0-9_]+\.ttf$/);
    const response=await fetch(url,{redirect:'error'});
    assert(response.ok,url.pathname);
    const data=Buffer.from(await response.arrayBuffer());
    verify(data);
    mkdirSync(dirname(target),{recursive:true});
    writeFileSync(target,data,{flag:'wx'});
  }
  total+=face.bytes;
}
console.log(files.length+' checked faces, '+total+' bytes');
