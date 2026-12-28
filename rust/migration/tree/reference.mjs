// The document tree of 1.x for each case of a file, one JSON line each,
// without its configuration.
//   node reference.mjs CASES OUT
// A case with `chapters` in the place of `markdown` is a book of one chapter
// in the language `locale`.
// A file `*.jsonl` has one case in each line and is set in every pinned face.
import {readFileSync,writeFileSync,appendFileSync} from 'node:fs';
import {createCiteprocEngine,STYLES,LOCALES} from '../../../packages/postext-citeproc/dist/index.js';
const published=process.argv[2].endsWith('.jsonl');
if(published)process.env.POSTEXT_RECIPE_FACES='1';else process.env.POSTEXT_FACES='cli';
const {p,load}=await import('../openers/faces.mjs');
const {bundleStart,buildBundle}=await load('bundle/index');
await p.initMathEngine();
p.registerCitationEngine(createCiteprocEngine({styles:STYLES,locales:LOCALES}));
const input=readFileSync(process.argv[2],'utf8');
if(published)await p.initMusicEngine();
const cases=published?input.split('\n').filter(Boolean).map(line=>JSON.parse(line)):JSON.parse(input).cases;
writeFileSync(process.argv[3],'');
for(const {key,markdown,config,resources,start,locale,chapters} of cases){
  // 1.x stops at some settings that mean nothing.
  let tree=null,error;
  try{const {config:_,...rest}=chapters?buildBundle({chapters,config,resources,locale},{cache:p.createMeasurementCache()})[0]:p.buildDocument({markdown,resources,...(start?{continuation:bundleStart(start)}:{})},config);tree=rest;}catch(e){if(!published)throw e;error=String(e).slice(0,200);}
  appendFileSync(process.argv[3],JSON.stringify({key,tree,error})+'\n');
}
