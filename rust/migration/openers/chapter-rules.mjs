// Freeze what 1.x places for the reduced inputs in chapter-rules.json.
//   node chapter-rules.mjs CASES OUT
// Each case is a chapter in the two faces of the command-line package. Rust
// composes the same file in crates/engine/tests/chapter_rules.rs. A changed
// reference has to be explained. Nothing rewrites it on its own.
// `nativeOnly` lists the notices Rust gives in a case where 1.x is silent.
// `start` is the state that the chapter takes from a book before it.
// `drawnElsewhere` holds the objects that Rust sets in a place of its own, by
// their index in the reference, and why.
import {readFileSync,writeFileSync} from 'node:fs';
import {createCiteprocEngine,STYLES,LOCALES} from '../../../packages/postext-citeproc/dist/index.js';
import {drawn,project} from './projection.mjs';

process.env.POSTEXT_FACES='cli';
const {p,load,missing}=await import('./faces.mjs');
const {bundleStart}=await load('bundle/index');
const round=v=>typeof v==='number'?Math.round(v*1e4)/1e4:Array.isArray(v)?v.map(round):
  v&&typeof v==='object'?Object.fromEntries(Object.entries(v).map(([k,x])=>[k,round(x)])):v;
await p.initMathEngine();
p.registerCitationEngine(createCiteprocEngine({styles:STYLES,locales:LOCALES}));
const {cases}=JSON.parse(readFileSync(process.argv[2],'utf8'));
// Where a pin was missed and what was cropped, with their reasons.
const floats=doc=>(doc.contentWarnings??[]).filter(w=>['floatPinMissed','floatCropped'].includes(w.kind))
  .map(({kind,resourceId,reason,requestedPage,share,pageIndex,sourceStart,sourceEnd})=>
    ({kind,resourceId,reason,requestedPage,share,page:pageIndex,source:sourceStart===undefined?undefined:[sourceStart,sourceEnd]}));
const rows=[];
for(const {key,markdown,config,resources,nativeOnly,drawnElsewhere,furniture,start} of cases){
  let placed,findings;
  try{
    const doc=p.buildDocument({markdown,resources,...(start?{continuation:bundleStart(start)}:{})},config);
    placed={...project(doc),drawn:drawn(doc)};
    findings=floats(doc);
    // Only some cases are about the running heads.
    if(!furniture)delete placed.design;
  }catch(error){
    throw new Error(key,{cause:error});
  }
  rows.push(JSON.stringify({key,markdown,config,...(resources?.length?{resources}:{}),...(nativeOnly?{nativeOnly}:{}),...(drawnElsewhere?{drawnElsewhere}:{}),...(furniture?{furniture}:{}),...(start?{start}:{}),placed:round(placed),...(findings.length?{findings}:{})}));
}
if(missing.size)console.error('unmeasured faces',[...missing]);
writeFileSync(process.argv[3],'{"cases":[\n'+rows.join(',\n')+'\n]}\n');
