// The document tree of 1.x for each case of a file, one JSON line each,
// without its configuration.
//   node reference.mjs CASES OUT
import {readFileSync,writeFileSync,appendFileSync} from 'node:fs';
import {createCiteprocEngine,STYLES,LOCALES} from '../../../packages/postext-citeproc/dist/index.js';
process.env.POSTEXT_FACES='cli';
const {p}=await import('../openers/faces.mjs');
await p.initMathEngine();
p.registerCitationEngine(createCiteprocEngine({styles:STYLES,locales:LOCALES}));
const {cases}=JSON.parse(readFileSync(process.argv[2],'utf8'));
writeFileSync(process.argv[3],'');
for(const {key,markdown,config,resources} of cases){
  const {config:_,...tree}=p.buildDocument({markdown,resources},config);
  appendFileSync(process.argv[3],JSON.stringify({key,tree})+'\n');
}
