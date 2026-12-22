// Run from the repository root. Read only the preceding packet and use
// exclusive creation for the new measurements. No network or host fonts.
import {strict as assert} from 'node:assert';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {createRequire} from 'node:module';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {inlineInputs,inlineFace,families,sep} from './inline-inputs.mjs';

const require=createRequire(new URL('../../../packages/postext-cli/package.json',import.meta.url));
const {SessionLibrary}=await import(pathToFileURL(require.resolve('postext/session')));
const [wasmPath,addonPath,output,control]=process.argv.slice(2);
if(!control)throw Error('inline-timing.mjs module.wasm addon.node new-file.json --before|before.json');
const before=control==='--before'?null:JSON.parse(readFileSync(control));
const wasm=await WebAssembly.compile(readFileSync(wasmPath));
assert.deepEqual(WebAssembly.Module.imports(wasm),[]);
const libraries={wasm:await SessionLibrary.fromWasm(wasm),node:new SessionLibrary(require(resolve(addonPath)))};
const packet={node:process.version,platform:process.platform,arch:process.arch,
  wasm:readFileSync(wasmPath).length,addon:readFileSync(addonPath).length,
  unit:'ms',percentiles:[50,95,99],warmups:5,samples:101,rows:[]};
function percentiles(ms){
  ms.sort((a,b)=>a-b);
  return packet.percentiles.map(p=>Number(ms[Math.ceil(ms.length*p/100)-1].toFixed(6)));
}
const bytes=r=>Buffer.byteLength(JSON.stringify(r));
const sha=r=>createHash('sha256').update(JSON.stringify(r)).digest('hex');
const font=readFileSync(inlineFace);
for(const n of [100,500,1000,5000]){
  for(const {key,row,a,b,config} of inlineInputs(readFileSync)){
    const input=Array(n).fill(row).join(sep);
    const mid=n/2,start=mid*(row.length+sep.length)+row.indexOf(a);
    const item={key,pages:n};
    const earlier=before?.rows.find(r=>r.key===key&&r.pages===n);
    for(const [host,library] of Object.entries(libraries)){
      const s=library.session();
      try{
        for(const family of families)s.registerFont(font,{family});
        s.open(input,{config,locale:'es'});
        const compose=performance.now(),summary=s.compose(),elapsed=performance.now()-compose;
        assert.equal(summary.pages,n,key);
        const metrics=[],full=[],edits=[];
        const seen=[];
        for(let i=0;i<packet.samples+packet.warmups;i++){
          const [old,text]=i%2?[b,a]:[a,b];
          const change={chapter:0,start,end:start+old.length,text};
          const t0=performance.now(),p=s.preview(change),t1=performance.now();
          const predicted=s.preview(change,true),t2=performance.now();
          const u=s.edit(change),t3=performance.now();
          if(i>=packet.warmups){
            metrics.push(t1-t0);
            full.push(t2-t1);
            edits.push(t3-t2);
          }
          assert.equal(p?.preservesFlow??null,before?true:null,key);
          assert.equal(u.reflow,before?'paragraph':'publication',key);
          assert.equal(u.statistics.parsedBlocks,before?1:n*2-1,key);
          assert.equal(u.statistics.composedPages,1,key);
          assert.deepEqual(u.damage.map(d=>d.page),[mid],key);
          const line=s.line(mid,0,0,true);
          if(predicted)assert.deepEqual(predicted.lines[0].glyphs,line.glyphs,key);
          const prior=structuredClone(line);
          if(before&&key==='link'){
            assert.equal(line.runs.find(r=>r.href)?.href,i%2?'https://example.org/cafe':'https://example.org/coffee');
            for(const r of prior.runs)delete r.href;
          }
          const hash=sha(line);
          if(i<2)seen.push({hash,preview:bytes(p),positioned:bytes(predicted),line:bytes(line)});
          else assert.equal(hash,seen[i%2].hash,key+' repeated edit');
          if(before)assert.equal(sha(prior),earlier.controls[i%2].hash,key+' previous line');
        }
        if(item.controls)assert.deepEqual(seen,item.controls,key+' host controls');
        item.controls=seen;
        item[host]={compose:Number(elapsed.toFixed(6)),preview:percentiles(metrics),
          positioned:percentiles(full),edit:percentiles(edits)};
        assert.equal(Buffer.from(s.source(0)).toString(),input,key);
      }finally{s.close();}
    }
    console.log(n,key,item.wasm.edit,item.node.edit);
    packet.rows.push(item);
  }
}
writeFileSync(output,JSON.stringify(packet,null,2)+'\n',{flag:'wx'});
