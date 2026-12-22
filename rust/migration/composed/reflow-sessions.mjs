// Capture the original full-page projection on each module. Compare
// every subsequent edit to the requested middle and final pages.
import {strict as assert} from 'node:assert';
import {readFileSync,writeFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {inlineFace,families} from './inline-inputs.mjs';
import {inputs,digest,projectSession,quantiles,checkFolio} from './reflow-inputs.mjs';

const require=createRequire(new URL('../../../packages/postext-cli/package.json',import.meta.url));
const {SessionLibrary}=await import(pathToFileURL(require.resolve('postext/session')));
const [wasmPath,addonPath,output,control,mode]=process.argv.slice(2);
if(!control)throw Error('reflow-sessions.mjs module.wasm addon.node new.json --before|before.json [--smoke]');
const tails=process.argv.includes('--tails'),settle=process.argv.includes('--settle');
const folios=process.argv.includes('--folios');
const previous=control==='--before'?null:JSON.parse(readFileSync(control));
const wasm=await WebAssembly.compile(readFileSync(wasmPath));
assert.deepEqual(WebAssembly.Module.imports(wasm),[]);
const libraries={wasm:await SessionLibrary.fromWasm(wasm),node:new SessionLibrary(require(resolve(addonPath)))};
const packet={node:process.version,platform:process.platform,arch:process.arch,
  wasm:readFileSync(wasmPath).length,addon:readFileSync(addonPath).length,
  unit:'ms',percentiles:[50,95,99],warmups:5,samples:mode==='--smoke'?3:101,rows:[]};
function fields(key,count,page){
  const {decorations,index,label}=page;
  const text=decorations.filter(d=>d.kind==='text').map(d=>d.line.text);
  assert.equal(text.length,2,key+' slots');
  assert.equal(decorations.filter(d=>d.kind==='fill').length,Number(key==='folio-columns'),key+' rules');
  return checkFolio(key,count,index,label,...text);
}

const bytes=v=>Buffer.byteLength(JSON.stringify(v));
const font=readFileSync(inlineFace);
for(const n of (mode==='--smoke'?[settle?32:8]:[100,500,1000,5000])){
  for(const {key,config,raw,changed,a,b,start,page:mid,tail} of inputs(n,tails,settle,folios)){
    const row={key,pages:n};
    const before=previous?.rows.find(r=>r.key===key&&r.pages===n);
    for(const [host,library] of Object.entries(libraries)){
      const s=library.session();
      try{
        for(const family of families)s.registerFont(font,{family});
        s.open(raw,{config,locale:'es'});
        const t=performance.now(),summary=s.compose(),elapsed=performance.now()-t;
        assert.equal(summary.pages,n,key);
        assert.equal(summary.diagnostics,0,key);
        const metrics=[],edits=[],read=[],seen=[],work=[];
        for(let i=0;i<packet.samples+packet.warmups;i++){
          const [old,text]=i%2?[b,a]:[a,b];
          const change={chapter:0,start,end:start+old.length,text};
          const t0=performance.now(),p=s.preview(change),t1=performance.now();
          const u=s.edit(change),t2=performance.now();
          const page=s.page(mid),t3=performance.now();
          if(i>=packet.warmups){
            metrics.push(t1-t0);edits.push(t2-t1);read.push(t3-t2);
          }
          assert.equal(p?.preservesFlow,false,key);
          assert.equal(u.reflow,previous&&!tail?'region':'publication',key);
          assert.equal(u.statistics.parsedBlocks,1,key);
          assert.equal(u.statistics.measured,1,key);
          assert.ok(u.statistics.converged,key);
          assert.equal(u.pages,n+Number(tail&&i%2===0),key);
          assert.deepEqual(u.removedPages,[n,n+Number(tail&&i%2===1)],key+' removed pages');
          const first=key==='folio-total'?0:mid;
          const damage=tail?u.pages-first:settle?12:key==='two'?2:1;
          assert.equal(u.statistics.reusedPages,u.pages-damage,key);
          assert.equal(u.statistics.composedPages,damage,key);
          assert.equal(u.damage.length,damage,key);
          for(let j=0;j<damage;j++)assert.equal(u.damage[j].page,first+j,key);
          const middle=projectSession(page);
          const final=s.page(u.pages-1);
          const lastPage=projectSession(final);
          if(folios){
            fields(key,u.pages,page);
            fields(key,u.pages,final);
            fields(key,u.pages,s.page(0));
          }
          const last=lastPage.at(-1);
          if(i<2){
            const all=[],slots=[];
            for(let j=0;j<u.pages;j++){
              const current=s.page(j);
              all.push(...projectSession(current));
              if(folios)slots.push(fields(key,u.pages,current));
            }
            assert.equal(Buffer.from(s.source(0)).toString(),i%2?raw:changed);
            const sha256=digest(all);
            seen.push({sha256,lines:all.length,middle,last,...folios?{fields:digest(slots)}:{}});
            work.push({reflow:u.reflow,preview:bytes(p),reply:bytes(u),page:bytes(page),statistics:u.statistics});
          }else{
            assert.deepEqual(middle,seen[i%2].middle,key+' repeated page');
            assert.deepEqual(last,seen[i%2].last,key+' shifted final line');
            assert.deepEqual(u.statistics,work[i%2].statistics,key+' stable work');
          }
        }
        if(row.controls)assert.deepEqual(seen,row.controls,key+' WASM vs Node');
        if(previous)assert.deepEqual(seen,before?.controls,key+' original pages');
        row.controls=seen;
        if(row.work)assert.deepEqual(work,row.work,key+' work counters and response bytes');
        row.work=work;
        row[host]={compose:Number(elapsed.toFixed(6)),preview:quantiles(metrics),edit:quantiles(edits),page:quantiles(read)};
        assert.equal(Buffer.from(s.source(0)).toString(),raw);
      }finally{s.close();}
    }
    console.log(n,key,JSON.stringify(row.wasm.edit),JSON.stringify(row.node.edit));
    packet.rows.push(row);
  }
}
writeFileSync(output,JSON.stringify(packet,null,2)+'\n',{flag:'wx'});
