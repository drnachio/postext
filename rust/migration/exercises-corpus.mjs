// Read unmodified project-host.mjs rows. Compose chapters independently so
// the records and their counters are available without continuation state.
import { createInterface } from 'node:readline';
import { createRequire } from 'node:module';
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { strict as assert } from 'node:assert';
const require = createRequire(new URL('../../packages/postext-cli/package.json', import.meta.url));
const load = name => import(pathToFileURL(require.resolve(name)).href);
const p=await load('postext');
const shaping=await load('postext/shaping');
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
await shaping.measureWithFontFiles({});
for(const [name,file] of [['EB Garamond','EBGaramond'],['Open Sans','OpenSans']]) {
  for(const s of ['400','400i','600','700','700i']) {
    if(name==='EB Garamond' && s==='600') continue;
    const bytes=readFileSync(new URL('../../packages/postext-cli/fonts/'+file+'-'+s+'.ttf',import.meta.url));
    shaping.noteMeasuredFace(name,parseInt(s),s.endsWith('i')?'italic':'normal',bytes);
  }
}
let chapters=0,records=0,failures=0;
const kinds={};
for await(const line of createInterface({input:process.stdin})) {
  if(!line.includes(':::exercise')) continue;
  const {file,request,locale,config,chapters:source}=JSON.parse(line);
  for(const c of source) {
    if(!/^:::exercise/m.test(c.markdown)) continue;
    const result={file,request,locale,chapter:c.file,markdown:c.markdown,config};
    try {
      const t=performance.now();
      const doc=p.buildDocument({markdown:c.markdown},config);
      result.ms=performance.now()-t;
      result.exercises=doc.exercises??[];
      result.points=result.exercises.map(e=>p.exercisePoints(e));
      result.public=p.exerciseDataOf(doc)?.exercises??null;
      result.digital=doc.exerciseDigital;
      for(const row of result.exercises)kinds[row.kind]=(kinds[row.kind]??0)+1;
      records+=result.exercises.length;
    } catch (e) {
      result.error=String(e);
      failures++;
    }
    ++chapters;
    if(!process.stdout.write(JSON.stringify(result)+'\n')) await new Promise(resolve=>process.stdout.once('drain',resolve));
  }
}
console.error(JSON.stringify({version:p.POSTEXT_VERSION,backend:p.activeEngineKind(),chapters,records,failures,kinds}));
