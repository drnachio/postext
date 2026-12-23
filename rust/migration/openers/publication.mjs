// Compare the text, pictures and interactive destinations of the same
// retained opening. Input, font bytes, cover and publication dates are fixed.
import assert from 'node:assert/strict';
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
import {join} from 'node:path';
import {renderToEpub} from '../../../packages/postext-epub/dist/index.js';

const require=createRequire(new URL('../../../packages/postext-cli/package.json',import.meta.url));
const load=name=>import(pathToFileURL(require.resolve(name)).href);
const p=await load('postext'),shaping=await load('postext/shaping'),pdf=await load('postext-pdf');
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
const read=name=>readFileSync(new URL(name,import.meta.url));
const fixture=JSON.parse(read('./publication.json'));
const {title,author,identifier,language,markdown,resources}=fixture;
const date=new Date(fixture.date),metadata={title,creators:[author],identifier,language,modified:date};
const png=read('../../../packages/postext-idml/corpus/pictures/lamp.png');
const face=new Uint8Array(read('../../../packages/postext-cli/fonts/EBGaramond-400.ttf'));
const bytes=id=>id==='lamp.png'?new Uint8Array(png):undefined;
const resourceBytes=id=>id==='lamp.png'?{bytes:bytes(id),mediaType:'image/png'}:undefined;
const uri='data:image/png;base64,'+png.toString('base64');
const missing=new Set();
await shaping.measureWithFontFiles({onUnmeasuredFont:f=>missing.add(f)});
const listings=process.argv.includes('--listings');
const bidi=process.argv.includes('--bidi');
const fit=bidi || process.argv.includes('--word-fit');
const boldFace=fit && process.argv.includes('--true-bold') ? new Uint8Array(read('../../../packages/postext-cli/fonts/EBGaramond-700.ttf')) : undefined;
for(const family of ['EB Garamond','Open Sans','serif','monospace',...(listings?['Courier New']:[])])
  for(const weight of [400,600,700])for(const style of ['normal','italic'])
    shaping.noteMeasuredFace(family,weight,style,boldFace && family==='EB Garamond' && weight===700 && style==='normal' ? boldFace : face);
const scriptFaces=new Map();
if(bidi)for(const script of ['Arabic','Hebrew']){
  const family='IBM Plex Sans '+script;
  const file='../../../packages/postext-pdf/src/__tests__/fixtures/bidi/IBMPlexSans'+script+'-Regular.ttf';
  const data=new Uint8Array(read(file));
  scriptFaces.set(family,data);
  shaping.noteMeasuredFace(family,400,'normal',data);
}
const out=process.argv[2],smoke=process.argv.includes('--smoke');
mkdirSync(out);
const results=[];
const tall=process.argv.includes('--tall-pages');
const pages=tall||process.argv.includes('--tab-pages');
const proofs=process.argv.includes('--proofs');
if(proofs)await p.initMathEngine();
async function capture(doc,name,span,dir,resources){
  const jobs=[[name,()=>pdf.renderToPdf(doc,{fontProvider:async()=>face.slice(),date,resourceBytes:bytes})]];
  if(name==='ua1.pdf'){
    jobs.push(['flow.epub',()=>renderToEpub([doc],{metadata,layout:'reflowable',resourceBytes})],
      ['fixed.epub',()=>renderToEpub([doc],{metadata,layout:'fixed',resourceBytes})],
      ['fixed.html',()=>p.renderHtmlBook([doc],{title,lang:language,mode:'multi',faces:[],pictureUrl:id=>id==='lamp.png'?uri:undefined})]);
  }
  if(pages){
    const idml=await load('postext-idml');
    jobs.push(['book.idml',()=>idml.idmlDocument({
      docs:[doc],title,resources,images:'embed',resourceBytes:bytes
    }).bytes]);
  }
  for(const [file,run] of jobs){
    const samples=[];
    let first;
    for(let n=smoke?0:-5;n<(smoke?1:101);n++){
      const start=performance.now();
      const value=await run();
      const elapsed=performance.now()-start;
      if(n>=0)samples.push(elapsed);
      const b=Buffer.from(value);
      if(!first){first=b;writeFileSync(join(dir,file),b,{flag:'wx'})}
      assert(first.equals(b),'non-deterministic '+span+' '+file);
    }
    samples.sort((a,b)=>a-b);
    results.push({span,file,bytes:first.length,...(smoke?{}:{p50:samples[50],p95:samples[95],p99:samples[99]})});
  }
}
const fields=tall?JSON.parse(read('./note-publications.json')):
  bidi?JSON.parse(read('./word-bidi.json')):
  fit?JSON.parse(read('./word-fit.json')):
  proofs?JSON.parse(read('./word-proofs.json')):
  listings?JSON.parse(read('./listing-words.json')):
  pages||process.argv.includes('--tabs')?JSON.parse(read('./word-tabs.json')):
  process.argv.includes('--sections')?JSON.parse(read('./word-sections.json')):
  process.argv.includes('--callouts')?JSON.parse(read('./word-boxes.json')):
  process.argv.includes('--figure-words')?JSON.parse(read('./figure-words.json')):undefined;
for(const span of fields?Object.keys(fields).sort():['page','column']){
  const dir=join(out,span);
  mkdirSync(dir);
  const config=structuredClone(fixture.config);
  config.headings.levels[0].span=fields?'column':span;
  if(fields){
    const {exchange}=await import('./exchange.mjs');
    const {markdown,position}=fields[span];
    Object.assign(config,fields[span].config);
    if(fields[span].first) Object.assign(config.headings.levels[0],{span:'column'},fields[span].first);
    const art=structuredClone(fixture.resources[0]);
    Object.assign(art,{caption:'Catalog entry.',note:'Catalog note.',placement:{position}});
    art.bitmap.height=64;
    const resources=[art];
    if(pages)config.pdfGeneration={conformance:['pdfa-2u','pdfua-1']};
    const doc=p.buildDocument({markdown,resources,metadata:{title,identifier}},config);
    assert(doc.converged,span);
    if(pages){
      await capture(doc,'ua1.pdf',span,dir,resources);
      continue;
    }
    // The logical writer takes PostextConfig. Keep the historical
    // resolved-input experiment separately reproducible.
    const flowConfig=process.argv.includes('--source-config')?config:doc.config;
    const family=config.bodyText.fontFamily;
    const scriptFace=scriptFaces.get(family);
    await exchange({load,fixture:{...fixture,markdown,resources},doc,
      face,scriptFace:scriptFace?{family,data:scriptFace}:undefined,bytes,dir,span,results,smoke,wordsOnly:true,fit,boldFace,flowConfig});
    continue;
  }
  if(process.argv.includes('--exchange')){
    const {exchange}=await import('./exchange.mjs');
    const doc=p.buildDocument({markdown,resources,metadata:{title,identifier}},config);
    assert(doc.converged && doc.pages.length===2);
    await exchange({load,fixture,doc,face,bytes,dir,span,results,smoke});
    continue;
  }
  for(const [name,conformance]of [['ua1.pdf',['pdfa-2u','pdfua-1']],['ua2.pdf',['pdfa-4','pdfua-2']]]){
    const doc=p.buildDocument({markdown,resources,metadata:{title,identifier}},
      {...config,pdfGeneration:{conformance}});
    assert(doc.converged);
    assert.equal(doc.pages.length,2);
    await capture(doc,name,span,dir,resources);
  }
}
// The PDF writer asks for this impossible face to distinguish
// fallback metrics from a registered one (measure/canvas/ink.ts).
assert.deepEqual([...missing].filter(f=>!f.includes('__postext_no_such_family__')),[]);
writeFileSync(join(out,'report.json'),JSON.stringify({
  version:p.POSTEXT_VERSION,engine:p.activeEngineKind(),node:process.version,unit:'ms',
  samples:smoke?0:101,warmups:smoke?0:5,results
},null,2)+'\n',{flag:'wx'});
