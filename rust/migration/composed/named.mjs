// Third, independent registration profile for #2482. Read every face and
// check it before importing the engine. A failed check leaves no trace.
import { readFileSync, mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
import { strict as assert } from 'node:assert';
import { createHash } from 'node:crypto';
import { projectLayout } from './layout-view.mjs';

const [original,cache,out] = process.argv.slice(2);
if (!out) throw Error('Usage: named.mjs original-host-traces font-directory new-output-directory');
const hash = data => createHash('sha256').update(data).digest('hex');
const root = new URL('../../../',import.meta.url);
const manifest = readFileSync(new URL('named-faces.json',import.meta.url));
const {version,timed:defaults,faces,unavailable} = JSON.parse(manifest);
assert.equal(version,1);
const inputs = readFileSync(join(original,'inputs.ndjson'));
const pinned = readFileSync(new URL('../baseline/composed/traces.sha256',import.meta.url),'utf8');
assert.equal(hash(inputs),pinned.split('\n').find(row => row.endsWith(' inputs.ndjson')).split(' ')[0]);

const datasets = faces.map(f=>{
  const file = f.origin==='cli' ? new URL('packages/postext-cli/fonts/'+f.file,root) : join(cache,f.file);
  const bytes = readFileSync(file);
  assert.equal(bytes.length,f.bytes,f.file);
  assert.equal(hash(bytes),f.sha256,f.file);
  return bytes;
});
const keyOf = ({family,weight,style})=>JSON.stringify([family.toLowerCase(),weight,style]);
const index = new Map(faces.map((f,i)=>[keyOf(f),i]));
assert.equal(index.size,faces.length);
const resolve = createRequire(new URL('packages/postext-idml/package.json',root)).resolve;
const load = name => import(pathToFileURL(resolve(name)).href);
const p = await load('postext');
const shaping = await load('postext/shaping');
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
const missing = new Set();
await shaping.measureWithFontFiles({onUnmeasuredFont:font=>missing.add(font)});
for(const [i,f] of faces.entries()){
  assert(shaping.noteMeasuredFace(f.family,f.weight,f.style,datasets[i]),f.file);
}
for(const family of unavailable) assert(!shaping.hasMeasuredFaces(family),family);
const proof = process.argv.includes('--ruby') ? await import('./ruby.mjs') : undefined;
const timed = proof?.timed ?? defaults;
const source = proof ? proof.controls(inputs) : inputs;
const expected=[], observations=[], times=[];
for(const line of source.toString().split('\n')){
  if(!line)continue;
  const {key,config,markdown,resources} = JSON.parse(line);
  const build = ()=>p.buildDocument({markdown,resources},config);
  missing.clear();
  const doc = build();
  const layout = projectLayout(p,doc);
  expected.push({key,layout});
  observations.push({key,doc,unmeasured:[...missing].sort()});
  if(!timed.includes(key)) continue;
  const ms=[];
  for(let n=0;n<106;n++){
    const start=performance.now();
    const next=build();
    const duration=performance.now()-start;
    assert.equal(next.pages.length,doc.pages.length,key);
    if(n===0||n===105) assert.deepEqual(projectLayout(p,next),layout);
    if(n>=5) ms.push(Math.round(duration*1e6)/1e6);
  }
  times.push({key,ms});
}
assert.equal(times.length,timed.length);

// Audit exact face requests from text drawing instructions outside timing.
// A cmap result by itself cannot identify which fallback the host shaped.
const hb=await shaping.loadHarfBuzz();
const handles=new Map();
const requested=new Set();
function observe({key,doc,unmeasured}){
  const fonts=new Map(), other={};
  for(const page of doc.pages){
    for(const item of p.pageDisplayList(doc,page.index).items){
      if(item.kind!=='text'){
        other[item.kind]=(other[item.kind]??0)+1;
        continue;
      }
      for(const line of item.lines) for(const run of line.runs){
        if(!run.text)continue;
        const face=p.parseFontString(run.fontString);
        assert(face,run.fontString);
        const id=keyOf(face);
        const row=fonts.get(id)??{...face,ordinal:index.get(id)??null,runs:0,scalars:0,unmapped:new Set()};
        fonts.set(id,row);
        row.runs++;
        row.scalars+=[...run.text].length;
        if(row.ordinal===null) continue;
        const n=row.ordinal;
        requested.add(n);
        if(!handles.has(n)) handles.set(n,hb.openFont(datasets[n],datasets[n]));
        for(const letter of run.text){
          const cp=letter.codePointAt(0);
          if(!hb.hasGlyph(handles.get(n),cp)) row.unmapped.add(cp);
        }
      }
    }
  }
  const requests=[...fonts.values()].map(({unmapped,...row})=>({
    ...row,unmapped:row.ordinal===null?null:[...unmapped].sort((a,b)=>a-b),
  }));
  return {key,unmeasured,requests,other};
}
const coverage=observations.map(observe);
const unused=faces.map((_,i)=>i).filter(i=>!requested.has(i));
mkdirSync(out);
const save=(name,bytes)=>writeFileSync(join(out,name),bytes,{flag:'wx'});
save('named-faces.json',manifest);
if(proof){
  save('inputs.ndjson',source);
  save('annotations.ndjson',observations.map(o=>JSON.stringify(proof.observe(p,o))+'\n').join(''));
}
save('unused.json',JSON.stringify(unused)+'\n');
for(const [name,rows] of Object.entries({expected,coverage,times})){
  save(name+'.ndjson',rows.map(v=>JSON.stringify(v)+'\n').join(''));
}
console.log(p.activeEngineKind(),faces.length,'registered,',requested.size,'direct requests,',
            coverage.length,'documents,',coverage.filter(o=>o.unmeasured.length).length,'with unmeasured fonts');
