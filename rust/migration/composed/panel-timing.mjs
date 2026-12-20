// Compare the previous protocol 1 page projection with a fitted one.
// A single position query should not require any page serialization.
import {strict as assert} from 'node:assert';
import {readFileSync,writeFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {cases} from './ribbonfit.mjs';

const require=createRequire(new URL('../../../packages/postext-cli/package.json',import.meta.url));
const {SessionLibrary}=await import(pathToFileURL(require.resolve('postext/session')));
const [wasmPath,addonPath,output,...options]=process.argv.slice(2);
if(!output)throw Error('panel-timing.mjs module.wasm addon.node new-file.ndjson [--baseline]');
const wasm=await WebAssembly.compile(readFileSync(wasmPath));
assert.deepEqual(WebAssembly.Module.imports(wasm),[]);
const libraries={wasm:await SessionLibrary.fromWasm(wasm),node:new SessionLibrary(require(resolve(addonPath)))};
const face=readFileSync(new URL('../../../packages/postext-cli/fonts/EBGaramond-400.ttf',import.meta.url));
const corpus=cases(),rows=[];
for(const key of ['h-fit-167','v-multi','r-fit-187']){
  const {config,markdown}=corpus.find(c=>c.key===key);
  const reference=new Map();
  for(const [host,library] of Object.entries(libraries)){
    const session=library.session();
    try{
      session.registerFont(face,{family:'EB Garamond'});
      session.open(markdown,{config,locale:'en'});
      session.compose();
      const f=session.page(0).composed.frames[0];
      assert.ok(f.scale<1&&f.scale>0,key);
      const n=f.panel.title.length;
      const queries=[['page',()=>session.page(0)],['glyphs',()=>session.page(0,true)]];
      if(!options.includes('--baseline')){
        assert.equal(session.capabilities().frameText,true);
        const l=f.panel.title.at(-1),vertical=l.writing.startsWith('vertical');
        const x=l.origin[0]+(vertical?l.bounds[2]:l.advance)/2;
        const y=l.origin[1]+(vertical?l.advance:l.bounds[3])/2;
        const [a,b,c,d,e,g]=f.transform;
        const p=[a*x+c*y+e,b*x+d*y+g];
        const hit=()=>session.frameTextAt(0,f.name,...p);
        assert.equal(hit()?.field,'title',key);
        assert.equal(hit().line,n-1,key);
        queries.push(['hit',hit]);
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
          assert.equal(query==='hit'?value.line:value.index,query==='hit'?n-1:0);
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
