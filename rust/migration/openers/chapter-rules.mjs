// Freeze what 1.x places for the reduced inputs in chapter-rules.json.
//   node chapter-rules.mjs CASES OUT
// Each case is a chapter in the two faces of the command-line package. Rust
// composes the same file in crates/engine/tests/chapter_rules.rs. A changed
// reference has to be explained. Nothing rewrites it on its own.
// `nativeOnly` lists the notices Rust gives in a case where 1.x is silent.
// `start` is the state that the chapter takes from a book before it.
// `drawnElsewhere` holds the objects that Rust sets in a place of its own, by
// their index in the reference, and why.
// `fault` says what 1.x does wrong in a case that Rust sets otherwise, and
// `own` has what Rust places there (POSTEXT_PLACED in the test prints it).
// `overHole` marks a case where 1.x prints a box or a title over a hole of the
// page. Rust keeps it clear, so its places have to differ.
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
// The titles with a design in the frames of composed pages, on the axes of
// their frame, with the elements in the order of their ids.
const rect=r=>[r.x,r.y,r.width,r.height];
const titles=doc=>doc.pages.flatMap(page=>(page.composed?.frames??[]).flatMap(frame=>{
  const blocks=frame.facingBlocks??(page.floats??[]).filter(b=>frame.blockIds.includes(b.id));
  return blocks.filter(b=>b.type==='heading'&&b.designOverlay).map(b=>[page.index,frame.name,frame.scale,rect(b.bbox),
    b.designOverlay.blocks.filter(e=>['text','box','rule','image'].includes(e.kind))
      .map(e=>[e.elementId,rect(e.bbox),(e.lines??[]).map(l=>l.text)]).sort((a,b)=>a[0]<b[0]?-1:1)]);
}));
const rows=[];
for(const {key,markdown,config,resources,nativeOnly,drawnElsewhere,overHole,fault,own,furniture,start} of cases){
  let placed,findings;
  try{
    const doc=p.buildDocument({markdown,resources,...(start?{continuation:bundleStart(start)}:{})},config);
    placed={...project(doc),drawn:drawn(doc)};
    findings=floats(doc);
    const designed=titles(doc);
    if(designed.length)placed.titles=designed;
    // Only some cases are about the running heads.
    if(!furniture)delete placed.design;
  }catch(error){
    throw new Error(key,{cause:error});
  }
  rows.push(JSON.stringify({key,markdown,config,...(resources?.length?{resources}:{}),...(nativeOnly?{nativeOnly}:{}),...(drawnElsewhere?{drawnElsewhere}:{}),...(overHole?{overHole}:{}),...(fault?{fault,own}:{}),...(furniture?{furniture}:{}),...(start?{start}:{}),placed:round(placed),...(findings.length?{findings}:{})}));
}
if(missing.size)console.error('unmeasured faces',[...missing]);
writeFileSync(process.argv[3],'{"cases":[\n'+rows.join(',\n')+'\n]}\n');
