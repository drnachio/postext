// Compare every line, outside the timing loop. Keep the missing link
// field visible in the before packet. Require all fields after adoption.
import {strict as assert} from 'node:assert';
import {createHash} from 'node:crypto';
import {readFileSync,writeFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
import {resolve} from 'node:path';
import {inlineInputs,inlineFace,families,sep} from './inline-inputs.mjs';
import {retained} from './inline-projection.mjs';
const require=createRequire(new URL('../../../packages/postext-cli/package.json',import.meta.url));
const {SessionLibrary}=await import(pathToFileURL(require.resolve('postext/session')));
const [wasmPath,addonPath,wasmRef,nativeRef,output,...flags]=process.argv.slice(2);
if(!output)throw Error('inline-check.mjs module.wasm addon.node 1x-wasm.json 1x-native.json output.json [--before]');
const before=flags.includes('--before');
const wasm=await WebAssembly.compile(readFileSync(wasmPath));
assert.deepEqual(WebAssembly.Module.imports(wasm),[]);
const libraries={wasm:await SessionLibrary.fromWasm(wasm),node:new SessionLibrary(require(resolve(addonPath)))};
const hosts=[wasmRef,nativeRef].map(path=>JSON.parse(readFileSync(path)));
assert.deepEqual(hosts.map(v=>v.engine),['wasm','native']);
const sizes=flags.includes('--smoke')?[100]:[100,500,1000,5000];
const font=readFileSync(inlineFace);
const digest=rows=>createHash('sha256').update(JSON.stringify(rows)).digest('hex');
const result={lines:0,missingTargets:0,matched:0,rows:[]};
for(const n of sizes){
  for(const {key,row,a,b,config} of inlineInputs(readFileSync)){
    const controls=hosts.map(h=>h.rows.find(r=>r.key===key&&r.pages===n).controls);
    assert.deepEqual(...controls,key+' 1.x engines');
    const mid=n/2,start=(row.length+sep.length)*mid+row.indexOf(a);
    const input=Array(n).fill(row).join(sep);
    const counts={key,pages:n,checked:n*2,missingTargets:0};
    for(const [host,library] of Object.entries(libraries)){
      const s=library.session();
      try{
        for(const family of families)s.registerFont(font,{family});
        s.open(input,{config,locale:'es'});
        assert.equal(s.compose().pages,n);
        const hashes=[];
        for(const [index,[old,text]] of [[a,b],[b,a]].entries()){
          const change={chapter:0,start,end:start+old.length,text};
          const trial=s.preview(change,true);
          const u=s.edit(change);
          assert.equal(u.reflow,before?'publication':'paragraph',key+' route');
          assert.equal(u.statistics.parsedBlocks,before?n*2-1:1,key);
          assert.equal(u.statistics.reusedPages,n-1,key);
          assert.deepEqual(u.damage.map(d=>d.page),[mid]);
          const ref=controls[0][index],rows=[];
          for(let page=0;page<n;page++){
            const l=s.line(page,0,0,true),item=retained(l,page);
            rows.push(item);
            if(page===mid){
              if(before)assert.equal(trial,null,key);
              else{
                assert.equal(trial.preservesFlow,true,key);
                const pred=trial.lines[0];
                assert.deepEqual(pred.glyphs,l.glyphs,key);
                const local=retained({...pred,bounds:l.bounds,baseline:l.baseline,source:l.source},page);
                assert.deepEqual(local,item,key+' local ink');
              }
            }
          }
          if(before&&key==='link'){
            // No session target in the old projection. Check geometry
            // and source offsets on every row against the authored text.
            const changed=row.replace(a,b);
            for(const [i,r] of rows.entries()){
              assert.equal(r.at(-1).href,undefined);
              const left=i*(row.length+sep.length)+(index===0&&i>mid?b.length-a.length:0);
              const length=index===0&&i===mid?changed.length:row.length;
              assert.deepEqual(r.slice(0,-1),[i,ref.middle[1],left,left+length,ref.middle[4]],key);
            }
            if(host==='node')counts.missingTargets+=n;
          }else{
            assert.deepEqual(rows[mid],ref.middle,key+' middle');
            assert.deepEqual(rows.at(-1),ref.last,key+' last');
            assert.equal(digest(rows),ref.sha256,key+' all rows');
          }
          hashes.push(digest(rows));
        }
        if(counts.hashes)assert.deepEqual(hashes,counts.hashes,key+' session hosts');
        counts.hashes=hashes;
      }finally{s.close();}
    }
    result.lines+=counts.checked;
    result.missingTargets+=counts.missingTargets;
    result.matched+=counts.checked-counts.missingTargets;
    result.rows.push(counts);
  }
}
writeFileSync(output,JSON.stringify(result,null,2)+'\n',{flag:'wx'});
console.log(result.matched,result.lines,result.missingTargets);
