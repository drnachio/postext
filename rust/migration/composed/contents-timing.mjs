// Compare the cost of publishing the generated addresses on snapshots.
// Use the same binary for a standalone read and a glyph request.
import {strict as assert} from 'node:assert';
import {readFileSync,writeFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {cases} from './contents.mjs';

const require=createRequire(new URL('../../../packages/postext-cli/package.json',import.meta.url));
const {SessionLibrary}=await import(pathToFileURL(require.resolve('postext/session')));
const [wasmPath,addonPath,output,...options]=process.argv.slice(2);
if(!output)throw Error('contents-timing.mjs module.wasm addon.node new-file.ndjson [--baseline]');
const wasm=await WebAssembly.compile(readFileSync(wasmPath));
assert.deepEqual(WebAssembly.Module.imports(wasm),[]);
const libraries={wasm:await SessionLibrary.fromWasm(wasm),node:new SessionLibrary(require(resolve(addonPath)))};
const face=readFileSync(new URL('../../../packages/postext-cli/fonts/EBGaramond-400.ttf',import.meta.url));
const corpus=cases(),rows=[];
for(const [key,n] of [['frame-basic',3],['flow-parts',6],['frame-columns',20]]){
  const {config,markdown}=corpus.find(c=>c.key===key);
  const reference=new Map();
  for(const [host,library] of Object.entries(libraries)){
    const session=library.session();
    try{
      session.registerFont(face,{family:'EB Garamond'});
      session.open(markdown,{config,locale:'en'});
      session.compose();
      const f=session.page(0).fragments;
      const slot=f.findIndex(v=>v.role==='navigation');
      assert.ok(slot>=0);
      assert.equal(f.filter(v=>v.role==='navigation').length,n,key);
      for(const [query,run] of [['page',()=>session.page(0)],['row',()=>session.fragment(0,slot)],['glyphs',()=>session.fragment(0,slot,true)]]){
        const result=run();
        if(!options.includes('--baseline')){
          assert.equal(session.capabilities().contentsEntries,true);
          assert.equal((query==='page'?result.fragments[slot]:result).generated.kind,'contents');
        }
        if(reference.has(query))assert.deepEqual(result,reference.get(query),key);
        reference.set(query,result);
        const ms=[];
        for(let i=0;i<106;i++){
          const start=performance.now(),value=run();
          const delta=performance.now()-start;
          if(i>=5)ms.push(Math.round(delta*1e6)/1e6);
          assert.equal(value.role,result.role);
        }
        const bytes=Buffer.byteLength(JSON.stringify(result));
        const ordered=ms.toSorted((a,b)=>a-b);
        const summary=[50,95,99].map(k=>ordered[k].toFixed(4)).join('/');
        console.log(key,host,query,n,bytes,summary);
        rows.push({key,host,query,n,bytes,ms});
      }
    }finally{session.close();}
  }
}
writeFileSync(output,rows.map(r=>JSON.stringify(r)+'\n').join(''),{flag:'wx'});
