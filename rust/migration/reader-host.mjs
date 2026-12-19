// Public reading outputs on retained documents. No font or cover payloads.
import assert from 'node:assert/strict';
import { readFileSync,writeFileSync,mkdirSync } from 'node:fs';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
import { renderToEpub } from '../../packages/postext-epub/dist/index.js';
const require = createRequire(new URL('../../packages/postext-cli/package.json', import.meta.url));
const load = name => import(pathToFileURL(require.resolve(name)).href);
const p = await load('postext');
const shaping = await load('postext/shaping');
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
await shaping.measureWithFontFiles({});
for(const [family,prefix] of [['EB Garamond','EBGaramond'],['Open Sans','OpenSans']]) {
  const variants = ['400','400i','700','700i'];
  if (prefix === 'OpenSans') variants.push('600');
  for(const suffix of variants) {
    const bytes=readFileSync(new URL('../../packages/postext-cli/fonts/'+prefix+'-'+suffix+'.ttf',import.meta.url));
    shaping.noteMeasuredFace(family,parseInt(suffix),suffix.endsWith('i')?'italic':'normal',bytes);
  }
}
const config={layout:{layoutType:'single'},footer:{elements:[]},header:{elements:[]},bodyText:{hyphenation:{enabled:false}}};
const chapters=[
  '# First chapter\n\nA *word* and a **mark**. Café & tea. Read [this](https://example.org/a?q=1&x=2).\n\n> A quotation.\n\n- Red\n- Blue\n\nA note.[^a]\n\n[^a]: Its *source* is clear.',
  '# Second chapter\n\n1. Open a file\n2. Read a line\n\n| Name | Value |\n| --- | ---: |\n| One | 12 |\n| Two | 23 |\n\n:::pagebreak\n\n## Finally\n\nA formula in words. The end.'
];
// The original independent-document sample resets numbering. Also run
// the actual multi-chapter front end so parity blanks are comparable.
const bundle=process.argv.includes('--bundle');
const docs=bundle?(await load('postext/bundle')).buildBundle({
  chapters:chapters.map((markdown,i)=>({markdown,title:'Test',file:i+'.md'})),
  config,resources:[]
},{cache:p.createMeasurementCache()}):chapters.map(markdown=>p.buildDocument({markdown},config));
const metadata={title:'Read & learn',creators:['A. Writer'],language:'en',identifier:'urn:uuid:3b9b8a2c-7f5e-4d43-9a3e-6a1f1f0c2b11',modified:new Date('2026-01-01T00:00:00Z')};
const dest=process.argv[2];if(dest)mkdirSync(dest,{recursive:true});
const measurements=[];
for(const [id,run] of [
  ['book.html',()=>p.renderHtmlBook(docs,{title:metadata.title,lang:metadata.language,mode:'multi',faces:[],pictureUrl:()=>undefined})],
  ['flow.epub',()=>renderToEpub(docs,{metadata,layout:'reflowable'})],
  ['fixed.epub',()=>renderToEpub(docs,{metadata,layout:'fixed'})],
]){
  let first;
  const ms=[];
  for(let i=-5;i<101;++i){
    const t=performance.now();
    const bytes=await run();
    const elapsed=performance.now()-t;
    if(i>=0)ms.push(elapsed);
    const b=Buffer.from(bytes);
    if(!first){first=b;if(dest)writeFileSync(dest+'/'+id,b)}
    assert(first.equals(b),'non-deterministic '+id);
  }
  ms.sort((a,b)=>a-b);
  measurements.push({id,bytes:first.length,p50:ms[50],p95:ms[95],p99:ms[99]});
}
console.log(JSON.stringify({version:p.POSTEXT_VERSION,engine:p.activeEngineKind(),node:process.version,n:101,warmup:5,unit:'ms',
  chapters,config,metadata,pages:docs.reduce((n,d)=>n+d.pages.length,0),measurements},null,2));
