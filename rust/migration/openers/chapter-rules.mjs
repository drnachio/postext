// Freeze what 1.x places for the reduced inputs in chapter-rules.json.
//   node chapter-rules.mjs CASES OUT
// Each case is a chapter in the two faces of the command-line package. Rust
// composes the same file in crates/engine/tests/chapter_rules.rs. A changed
// reference has to be explained. Nothing rewrites it on its own.
// `nativeOnly` lists the notices Rust gives in a case where 1.x is silent.
import {readFileSync,writeFileSync} from 'node:fs';
import {createCiteprocEngine,STYLES,LOCALES} from '../../../packages/postext-citeproc/dist/index.js';
import {p,missing} from './faces.mjs';
import {project} from './projection.mjs';

const round=v=>typeof v==='number'?Math.round(v*1e4)/1e4:Array.isArray(v)?v.map(round):
  v&&typeof v==='object'?Object.fromEntries(Object.entries(v).map(([k,x])=>[k,round(x)])):v;
await p.initMathEngine();
p.registerCitationEngine(createCiteprocEngine({styles:STYLES,locales:LOCALES}));
const {cases}=JSON.parse(readFileSync(process.argv[2],'utf8'));
const rows=[];
for(const {key,markdown,config,resources,nativeOnly} of cases){
  let placed;
  try{
    placed=project(p.buildDocument({markdown,resources},config));
  }catch(error){
    throw new Error(key,{cause:error});
  }
  rows.push(JSON.stringify({key,markdown,config,...(resources?.length?{resources}:{}),...(nativeOnly?{nativeOnly}:{}),placed:round(placed)}));
}
if(missing.size)console.error('unmeasured faces',[...missing]);
writeFileSync(process.argv[3],'{"cases":[\n'+rows.join(',\n')+'\n]}\n');
