// Measure the 1.x public document builder with retained tapes and cache.
// Each edition and each host uses independent state. This is the actual
// host boundary, including the cost of providing the changed Markdown.
import {strict as assert} from 'node:assert';
import {createHash} from 'node:crypto';
import {readFileSync,writeFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
import {inlineInputs,inlineFace,families,sep} from './inline-inputs.mjs';
import {legacy} from './inline-projection.mjs';
const require=createRequire(new URL('../../../packages/postext-cli/package.json',import.meta.url));
const p=await import(pathToFileURL(require.resolve('postext')));
const shaping=await import(pathToFileURL(require.resolve('postext/shaping')));
const host=p.activeEngineKind(),[output,option]=process.argv.slice(2);
assert.equal(host,process.env.POSTEXT_ENGINE);
assert.ok(output,'supply an exclusive output file');
const missing=new Set();
await shaping.measureWithFontFiles({onUnmeasuredFont:f=>missing.add(f)});
const bytes=readFileSync(inlineFace);
for(const family of families)for(const weight of [400,600,700])for(const style of ['normal','italic'])
  shaping.noteMeasuredFace(family,weight,style,bytes);
const digest=rows=>createHash('sha256').update(JSON.stringify(rows)).digest('hex');
const sizes=option==='--smoke'?[100]:[100,500,1000,5000];
const count=option==='--smoke'?3:101;
const result={node:process.version,platform:process.platform,arch:process.arch,
  engine:host,version:p.POSTEXT_VERSION,unit:'ms',percentiles:[50,95,99],warmups:5,samples:count,rows:[]};
for(const n of sizes){
  for(const {key,row,a,b,config} of inlineInputs(readFileSync)){
    const mid=n/2,start=mid*(row.length+sep.length)+row.indexOf(a);
    const raw=Array(n).fill(row).join(sep);
    const changed=raw.slice(0,start)+b+raw.slice(start+a.length);
    const cache=p.createMeasurementCache(),tapes=p.createLayoutTapes();
    const build=markdown=>p.buildDocument({markdown},config,cache,{tapes});
    const clock=performance.now(),first=build(raw),compose=performance.now()-clock;
    const initial=legacy(first);
    assert.equal(first.pages.length,n,key);
    assert.equal(initial.length,n,key);
    const controls=[],edits=[];
    for(let i=0;i<result.warmups+count;i++){
      const markdown=i%2?raw:changed;
      const t=performance.now(),doc=build(markdown),elapsed=performance.now()-t;
      if(i>=result.warmups)edits.push(elapsed);
      assert.equal(doc.pages.length,n,key);
      const rows=legacy(doc);
      if(i<2){
        const clean=legacy(p.buildDocument({markdown},config));
        assert.deepEqual(rows,clean,key+' tapes vs clean');
        if(i===1)assert.deepEqual(rows,initial,key+' reverse');
        controls.push({sha256:digest(rows),middle:rows[mid],last:rows.at(-1)});
      }else assert.equal(digest(rows),controls[i%2].sha256,key+' all rows');
    }
    edits.sort((a,b)=>a-b);
    const edit=result.percentiles.map(q=>Number(edits[Math.ceil(q*count/100)-1].toFixed(6)));
    result.rows.push({key,pages:n,controls,compose:Number(compose.toFixed(6)),edit});
    console.log(host,n,key,edit);
  }
}
assert.deepEqual([...missing],[]);
writeFileSync(output,JSON.stringify(result,null,2)+'\n',{flag:'wx'});
