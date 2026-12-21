// Compare a small field query with reading a line and a complete price list.
import {strict as assert} from 'node:assert';
import {createHash} from 'node:crypto';
import {readFileSync,writeFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {casesWithPrice} from './aligned.mjs';

const require=createRequire(new URL('../../../packages/postext-cli/package.json',import.meta.url));
const {SessionLibrary}=await import(pathToFileURL(require.resolve('postext/session')));
const [wasmPath,addonPath,output,mode]=process.argv.slice(2);
if(!output||!mode)throw Error('field-timing.mjs module.wasm addon.node new-file.ndjson --baseline|before.ndjson');
const wasm=await WebAssembly.compile(readFileSync(wasmPath));
assert.deepEqual(WebAssembly.Module.imports(wasm),[]);
const libraries={wasm:await SessionLibrary.fromWasm(wasm),node:new SessionLibrary(require(resolve(addonPath)))};
const face=readFileSync(new URL('../../../packages/postext-cli/fonts/EBGaramond-400.ttf',import.meta.url));
const baseline=mode==='--baseline'?null:readFileSync(mode,'utf8').trim().split('\n').map(l=>JSON.parse(l));
const corpus=casesWithPrice({}),rows=[];
for(const [key,search,n] of [['decimal-comma','Café',0],['start-dots','Café',0],['table-40','21 bags',20]]){
  const {config,markdown}=corpus.find(c=>c.key===key);
  const reference=new Map();
  for(const [host,library] of Object.entries(libraries)){
    const session=library.session();
    try{
      session.registerFont(face,{family:'EB Garamond'});
      session.open(markdown,{config,locale:'en'});
      session.compose();
      const start=markdown.indexOf(search),edit={chapter:0,start,end:start+1,text:'W'};
      assert.ok(start>=0&&session.line(0,n,0).text.startsWith(search),key);
      const queries=[['page',()=>session.page(0)],['glyphs',()=>session.page(0,true)],
        ['line',()=>session.line(0,n,0)],['preview',()=>session.preview(edit)]];
      assert.ok(session.preview(edit).lines[0].text.startsWith('W'));
      if(baseline){
        assert.equal(session.capabilities().tabStops,true);
        const load=()=>session.tabs(0,n,0);
        assert.equal(load().length,key==='table-40'?2:1);
        assert.deepEqual(load(),session.line(0,n,0,true).tabs);
        assert.equal(session.line(0,n,0).tabs,undefined);
        queries.push(['tabs',load]);
      }else assert.equal(session.line(0,n,0).tabs,undefined);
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
        const digest=createHash('sha256').update(JSON.stringify(result,(k,v)=>k==='tabs'?undefined:v)).digest('hex');
        if(baseline&&query!=='tabs'){
          const original=baseline.find(r=>r.key===key&&r.host===host&&r.query===query);
          assert.equal(digest,original.digest,key+' '+query);
        }
        const ordered=ms.toSorted((a,b)=>a-b);
        const summary=[50,95,99].map(k=>ordered[k].toFixed(4)).join('/');
        console.log(key,host,query,n,bytes,summary);
        rows.push({key,host,query,n,bytes,digest,ms});
      }
    }finally{session.close();}
  }
}
writeFileSync(output,rows.map(r=>JSON.stringify(r)+'\n').join(''),{flag:'wx'});
