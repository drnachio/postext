// The CLI has no SCORM command. Measure the installed publication API.
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
import { renderToScorm } from '../../packages/postext-scorm/dist/index.js';
const require = createRequire(new URL('../../packages/postext-cli/package.json', import.meta.url));
const load = name => import(pathToFileURL(require.resolve(name)).href);
const p = await load('postext');
const shaping = await load('postext/shaping');
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
await shaping.measureWithFontFiles({});
for(const [family,filename,weight] of [['EB Garamond','EBGaramond',400],['Open Sans','OpenSans',600]]) {
  const bytes = readFileSync(new URL('../../packages/postext-cli/fonts/'+filename+'-'+weight+'.ttf',import.meta.url));
  shaping.noteMeasuredFace(family,weight,'normal',bytes);
}
const config = {layout:{layoutType:'single'},exercises:{digital:{passingScore:60}}};
const chapters = [
  '# Plants\n\nPlants make their food.\n\n:::exercise\nTrue or false?\n\n- [x] Leaves are green.\n:::',
  '# Animals\n\nAnimals eat plants or other animals.\n\n:::exercise\nChoose.\n\n1. Which one flies?\n   - [ ] A dog\n   - [x] A bird\n:::',
];
const docs = chapters.map(markdown=>p.buildDocument({markdown},config));
const metadata = {title:'Nature',language:'en',identifier:'urn:uuid:3b9b8a2c-7f5e-4d43-9a3e-6a1f1f0c2b11'};
const folder=process.argv[2];
if (folder) {
  mkdirSync(folder,{recursive:true});
  writeFileSync(folder+'/records.json', JSON.stringify(docs.map(({exercises, exerciseDigital})=>({exercises,exerciseDigital})),null,2));
}
const samples = {};
for(let i=0;i<(folder?1:101);++i) {
  for(const version of ['1.2','2004']) for(const layout of ['fixed','reflowable']) {
    const start = performance.now();
    const bytes = await renderToScorm(docs,{version,layout,metadata});
    const ms = performance.now()-start;
    assert.equal(bytes[0],80);
    if(folder) writeFileSync(folder+'/'+version+'-'+layout+'.zip',bytes);
    (samples[version+'-'+layout]??=[]).push([+ms.toFixed(6),bytes.length]);
  }
}
console.log(JSON.stringify({version:p.POSTEXT_VERSION,backend:p.activeEngineKind(),node:process.version,
  chapters,config,metadata,samples,peakKiB:process.resourceUsage().maxRSS}));
