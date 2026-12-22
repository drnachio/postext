// Time the public 1.x document operation with independent caches in
// each case. The parent supplies the changed Markdown as a whole string.
import {strict as assert} from 'node:assert';
import {readFileSync,writeFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
import {inlineFace,families} from './inline-inputs.mjs';
import {inputs,digest,quantiles,projectHost,checkFolio} from './reflow-inputs.mjs';

const require=createRequire(new URL('../../../packages/postext-cli/package.json',import.meta.url));
const p=await import(pathToFileURL(require.resolve('postext')));
const shaping=await import(pathToFileURL(require.resolve('postext/shaping')));
const host=p.activeEngineKind(),[output,option]=process.argv.slice(2);
assert.equal(host,process.env.POSTEXT_ENGINE);
assert.ok(output,'supply an exclusive output file');
function fields(key,doc){
  return doc.pages.map((page,index)=>{
    const text=k=>page[k]?.blocks?.filter(b=>b.kind==='text').map(b=>b.lines.map(l=>l.text).join('')).join('')??'';
    return checkFolio(key,doc.pages.length,index,page.pageLabel,text('header'),text('footer'));
  });
}
const missing=new Set();
await shaping.measureWithFontFiles({onUnmeasuredFont:f=>missing.add(f)});
const bytes=readFileSync(inlineFace);
for(const family of families)for(const weight of [400,600,700])for(const style of ['normal','italic'])
  shaping.noteMeasuredFace(family,weight,style,bytes);

const settle=process.argv.includes('--settle'),folios=process.argv.includes('--folios');
const sizes=option==='--smoke'?[settle?32:8]:[100,500,1000,5000];
const count=option==='--smoke'?3:101;
const result={node:process.version,platform:process.platform,arch:process.arch,
  engine:host,version:p.POSTEXT_VERSION,unit:'ms',percentiles:[50,95,99],warmups:5,samples:count,rows:[]};
const tails=process.argv.includes('--tails');
for(const n of sizes){
  for(const {key,config,raw,changed,page,tail} of inputs(n,tails,settle,folios)){
    const cache=p.createMeasurementCache(),tapes=p.createLayoutTapes();
    const build=markdown=>p.buildDocument({markdown},config,cache,{tapes});
    const clock=performance.now(),first=build(raw),compose=performance.now()-clock;
    const initial=digest(projectHost(first));
    assert.equal(first.pages.length,n,key);
    const controls=[],edits=[];
    for(let i=0;i<result.warmups+count;i++){
      const markdown=i%2?raw:changed;
      const t=performance.now(),doc=build(markdown),elapsed=performance.now()-t;
      if(i>=result.warmups)edits.push(elapsed);
      assert.equal(doc.pages.length,n+Number(tail&&i%2===0),key);
      const rows=projectHost(doc),sha256=digest(rows);
      if(i<2){
        const fresh=p.buildDocument({markdown},config);
        const clean=projectHost(fresh);
        if(folios)assert.deepEqual(fields(key,doc),fields(key,fresh),key+' printed fields');
        assert.deepEqual(rows,clean,key+' tapes vs clean');
        if(i===1)assert.equal(sha256,initial,key+' reverse');
        controls.push({sha256,lines:rows.length,middle:rows.filter(r=>r[0]===page),last:rows.at(-1),
          ...folios?{fields:digest(fields(key,doc))}:{} });
      }else{
        assert.equal(sha256,controls[i%2].sha256,key+' all positions');
        if(folios)assert.equal(digest(fields(key,doc)),controls[i%2].fields,key+' all fields');
      }
    }
    const edit=quantiles(edits);
    result.rows.push({key,pages:n,controls,compose:Number(compose.toFixed(6)),edit});
    console.log(host,n,key,edit);
  }
}
assert.deepEqual([...missing],[]);
writeFileSync(output,JSON.stringify(result,null,2)+'\n',{flag:'wx'});
