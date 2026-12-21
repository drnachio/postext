// Compare a selective line request to a full projection on a single
// Japanese sheet. The engine is warm and both real font bytes and
// the publishing fixture live in the checkout.
import {strict as assert} from 'node:assert';
import {createHash} from 'node:crypto';
import {readFileSync,writeFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {jpFace,readingInputs} from './reading-inputs.mjs';

const require=createRequire(new URL('../../../packages/postext-cli/package.json',import.meta.url));
const {SessionLibrary}=await import(pathToFileURL(require.resolve('postext/session')));
const [wasmPath,addonPath,output,mode,flag]=process.argv.slice(2);
if(!output||!mode)throw Error('reading-timing.mjs module.wasm addon.node new-file.ndjson --baseline|before.ndjson [--smoke]');
const bytes=readFileSync(wasmPath),wasm=await WebAssembly.compile(bytes);
assert.deepEqual(WebAssembly.Module.imports(wasm),[]);
const libraries={wasm:await SessionLibrary.fromWasm(wasm),node:new SessionLibrary(require(resolve(addonPath)))};
const face=readFileSync(jpFace);
const baseline=mode==='--baseline'?null:readFileSync(mode,'utf8').trim().split('\n').map(l=>JSON.parse(l));
const rows=[];
for(const {key,markdown,config} of readingInputs(readFileSync).filter(c=>c.key.startsWith('book-'))){
  const reference=new Map();
  for(const [host,library] of Object.entries(libraries)){
    const session=library.session();
    try{
      session.registerFont(face,{family:'Noto Serif JP'});
      session.open(markdown,{config,locale:'ja'});
      assert.equal(session.compose().pages,1,key);
      const start=markdown.indexOf('せん'),edit={chapter:0,start,end:start+2,text:'せい'};
      assert.ok(start>=0&&session.line(0,0,0).text==='私の先生は本を見た。',key);
      const queries=[['page',()=>session.page(0)],['glyphs',()=>session.page(0,true)],
        ['line',()=>session.line(0,0,0)],['detail',()=>session.line(0,0,0,true)],['preview',()=>session.preview(edit)]];
      const trial=session.preview(edit);
      assert.equal(session.line(0,0,0).readings,undefined,key);
      if(baseline){
        assert.equal(session.capabilities().rubyReadings,true,key);
        const load=()=>session.readings(0,0,0);
        const items=load();
        assert.equal(items.length,3,key);
        assert.equal(items[0].text,'せん',key);
        assert.deepEqual(items,session.line(0,0,0,true).readings,key);
        assert.equal(trial.lines[0].text,session.line(0,0,0).text,key);
        assert.equal(trial.lines[0].readings[0].text,'せい',key);
        assert.equal(trial.lines[0].readings[0].source,null,key);
        assert.equal(trial.preservesFlow,true,key);
        assert.deepEqual(load(),items,key);
        queries.push(['readings',load]);
      }else{
        assert.equal(session.line(0,0,0,true).readings,undefined,key);
        assert.ok(!session.capabilities().rubyReadings);
        assert.equal(trial,null,key);
      }
      for(const [query,run] of queries){
        const result=run();
        if(reference.has(query))assert.deepEqual(result,reference.get(query),key+' '+query);
        reference.set(query,result);
        const ms=[];
        if(flag!=='--smoke')for(let i=0;i<106;i++){
          const start=performance.now(),value=run();
          const delta=performance.now()-start;
          if(i>=5)ms.push(Math.round(delta*1e6)/1e6);
          if(query==='preview'&&!baseline)assert.equal(value,null);
          else assert.ok(value);
        }
        const json=JSON.stringify(result);
        const bytes=Buffer.byteLength(json);
        const digest=createHash('sha256').update(JSON.stringify(result,(k,v)=>
          (k==='readings'||k==='readingIndex')?undefined:v)).digest('hex');
        if(baseline&&query!=='readings'){
          const original=baseline.find(r=>r.key===key&&r.host===host&&r.query===query);
          if(query==='preview'){
            assert.equal(original.digest,createHash('sha256').update('null').digest('hex'));
          }else assert.equal(digest,original.digest,key+' '+query);
        }
        const ordered=ms.toSorted((a,b)=>a-b);
        const summary=ms.length?[50,95,99].map(k=>ordered[k].toFixed(4)).join('/'):'-';
        console.log(key,host,query,bytes,summary);
        rows.push({key,host,query,bytes,digest,ms});
      }
    }finally{session.close();}
  }
}
writeFileSync(output,rows.map(r=>JSON.stringify(r)+'\n').join(''),{flag:'wx'});
