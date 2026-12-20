// Time reading a placed opening and previewing an edit.
import {strict as assert} from 'node:assert';
import {readFileSync,writeFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {cases} from './initials.mjs';

const require=createRequire(new URL('../../../packages/postext-cli/package.json',import.meta.url));
const {SessionLibrary}=await import(pathToFileURL(require.resolve('postext/session')));
const [wasmPath,addonPath,output,...options]=process.argv.slice(2);
if(!output)throw Error('opening-timing.mjs module.wasm addon.node new-file.ndjson [--baseline]');
const wasm=await WebAssembly.compile(readFileSync(wasmPath));
assert.deepEqual(WebAssembly.Module.imports(wasm),[]);
const libraries={wasm:await SessionLibrary.fromWasm(wasm),node:new SessionLibrary(require(resolve(addonPath)))};
const face=readFileSync(new URL('../../../packages/postext-cli/fonts/EBGaramond-400.ttf',import.meta.url));
const corpus=cases(),rows=[];
for(const key of ['default','hang','lead']){
  const {config,markdown}=corpus.find(c=>c.key===key);
  const reference=new Map();
  for(const [host,library] of Object.entries(libraries)){
    const session=library.session();
    try{
      session.registerFont(face,{family:'EB Garamond'});
      session.open(markdown,{config,locale:'en'});
      session.compose();
      const before=options.includes('--baseline');
      const start=markdown.indexOf('Half past'),edit={chapter:0,start,end:start+1,text:'W'};
      assert.ok(start>=0,key);
      const n=session.page(0).fragments.findIndex(f=>f.lines.length);
      const queries=[['page',()=>session.page(0)],['glyphs',()=>session.page(0,true)],['preview',()=>session.preview(edit)]];
      assert.equal(session.preview(edit).opening?.initial.letter.text,before?undefined:'W');
      if(!before){
        assert.equal(session.capabilities().paragraphOpenings,true);
        const load=()=>session.opening(0,n);
        assert.equal(load().initial.word,key==='hang'?'“‘Half':'Half');
        queries.push(['opening',load]);
      }
      for(const [query,run] of queries){
        const result=run();
        if(reference.has(query))assert.deepEqual(result,reference.get(query),key);
        reference.set(query,result);
        const ms=[];
        for(let i=0;i<106;i++){
          const start=performance.now(),value=run();
          const delta=performance.now()-start;
          if(i>=5)ms.push(Math.round(delta*1e6)/1e6);
          assert.ok(value);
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
