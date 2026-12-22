// Use the original buildDocument path with identical resource metadata,
// body text and font bytes. Only the public builder is timed.
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
import {families,inlineFace} from './inline-inputs.mjs';
import {plateProjection} from './plates.mjs';
import {units,quantiles} from './reflow-inputs.mjs';

const require=createRequire(new URL('../../../packages/postext-cli/package.json',import.meta.url));
const p=await import(pathToFileURL(require.resolve('postext')));
const shaping=await import(pathToFileURL(require.resolve('postext/shaping')));
const host=p.activeEngineKind();
assert.equal(host,process.env.POSTEXT_ENGINE);
const missing=new Set();
await shaping.measureWithFontFiles({onUnmeasuredFont:f=>missing.add(f)});
const bytes=readFileSync(inlineFace);
for(const family of families)for(const weight of [400,600,700])for(const style of ['normal','italic'])
  shaping.noteMeasuredFace(family,weight,style,bytes);

const transitions=process.argv.includes('--transitions');
const literal=process.argv.includes('--literal');
if(literal)await p.initMathEngine();
const review=literal||transitions||process.argv.includes('--review');
function control(doc,plates){
  const figures=[],lines=[],headings=[];
  for(const page of doc.pages){
    for(const f of page.floats??[]){
      if(f.type!=='resource')continue;
      const {x,y,width,height}=f.bbox;
      figures.push([page.index,f.columnIndex,f.resourceBlock.resource.id,true,...[x,y,width,height].map(units),
        f.resourceBlock.captionLines.map(l=>l.text)]);
    }
    for(const column of page.columns)for(const f of column.blocks){
      if(literal&&f.type==='resource'){
        const {x,y,width,height}=f.bbox;
        figures.push([page.index,f.columnIndex,f.resourceBlock.resource.id,false,...[x,y,width,height].map(units),
          f.resourceBlock.captionLines.map(l=>l.text)]);
      }
      const title=transitions&&f.type==='heading';
      if(!title&&f.type!=='paragraph')continue;
      for(const l of f.lines){
        const {x,y,width,height}=l.bbox;
        (title?headings:lines).push([page.index,f.columnIndex,l.text,l.sourceStart,l.sourceEnd,...[x,y,width,height,l.baseline].map(units)]);
      }
    }
  }
  return {...transitions?{headings}:{},...review?{review:(doc.contentWarnings??[]).map(d=>({...d}))}:{},...plates?{art:plateProjection(doc,p)}:{},pages:doc.pages.length,figures,lines,converged:doc.converged,passes:doc.iterationCount,
    warnings:(doc.contentWarnings??[]).map(d=>[d.kind,d.resourceId,d.pageIndex])};
}

const count=process.argv.includes('--smoke')?3:101;
const samples=readFileSync(0,'utf8').trim().split('\n').map(s=>JSON.parse(s));
const bundle=samples.some(row=>row.compact)?await import(pathToFileURL(require.resolve('postext/bundle'))):null;
for(const {key,config,resources:raw,markdown,changed,plates,compact} of samples){
  const resources=compact?raw.map(spec=>bundle.resourceFromSpec(spec)):raw;
  const solve=markdown=>p.buildDocument({markdown,resources},config);
  const controls=[control(solve(markdown),plates),control(solve(changed),plates)];
  const times=[];
  for(let n=0;n<count+5;n++){
    const start=performance.now();
    const doc=solve(markdown);
    const duration=performance.now()-start;
    if(n>=5)times.push(duration);
    assert.deepEqual(control(doc,plates),controls[0],key);
  }
  console.log(JSON.stringify({key,host,count,controls,ms:quantiles(times)}));
}
assert.deepEqual([...missing],[]);
