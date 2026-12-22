// Pin both public 1.x paths and package their actual reading editions.
import assert from 'node:assert/strict';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
import { renderToEpub } from '../../../packages/postext-epub/dist/index.js';

const require=createRequire(new URL('../../../packages/postext-cli/package.json',import.meta.url));
const load=id=>import(pathToFileURL(require.resolve(id)).href);
const p=await load('postext'),shaping=await load('postext/shaping');
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
const missing=new Set();
await shaping.measureWithFontFiles({onUnmeasuredFont:f=>missing.add(f)});
for(const [path,families] of [
  ['apps/web/public/fonts/Lora-Regular.ttf',['Lora','EB Garamond','Open Sans','serif','monospace']],
  ['packages/postext-pdf/src/__tests__/fixtures/bidi/IBMPlexSansArabic-Regular.ttf',['IBM Plex Sans Arabic']]
]){
  const face=new Uint8Array(readFileSync(new URL('../../../'+path,import.meta.url)));
  for(const name of families)for(const weight of [400,600,700])for(const style of ['normal','italic'])
    shaping.noteMeasuredFace(name,weight,style,face);
}
const {markdown,config,title,language,identifier,date}=JSON.parse(readFileSync(new URL('../inline-reader.json',import.meta.url)));
const metadata={title,creators:['Postext'],language,identifier,modified:new Date(date)};
const doc=p.buildDocument({markdown},config);
const dest=process.argv[2];
mkdirSync(dest);
const objects=doc.blocks.flatMap(b=>b.lines.flatMap(l=>(l.segments??[]).flatMap(({chip,swatch,width})=>
  chip?[{kind:'chip',id:chip.styleId,runs:chip.runs.map(r=>r.text),field:chip.field?.name,width}]:
  swatch?[{kind:'swatch',...swatch,width}]:[])));
const data=[];
for(const [name,run] of [
  ['book.html',()=>p.renderHtmlBook([doc],{title,lang:language,mode:'multi',faces:[],pictureUrl:()=>undefined})],
  ['flow.epub',()=>renderToEpub([doc],{metadata,layout:'reflowable'})],
  ['fixed.epub',()=>renderToEpub([doc],{metadata,layout:'fixed'})],
]){
  const first=Buffer.from(await run());
  writeFileSync(dest+'/'+name,first);
  const ms=[];
  for(let i=-4;i<101;++i){
    const t=performance.now();
    const bytes=await run();
    const dt=performance.now()-t;
    if(i>=0)ms.push(dt);
    assert.ok(first.equals(Buffer.from(bytes)),name);
  }
  ms.sort((a,b)=>a-b);
  data.push({name,bytes:first.length,p50:ms[50],p95:ms[95],p99:ms[99]});
}
assert.deepEqual([...missing],[]);
console.log(JSON.stringify({version:p.POSTEXT_VERSION,engine:p.activeEngineKind(),node:process.version,n:101,
  warmup:5,unit:'ms',pages:doc.pages.length,objects,data},null,2));
