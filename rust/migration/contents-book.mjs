// Compare publication from one retained example with a fixed set of face aliases.
// Family aliases use the same bytes across hosts and direct Rust.
import assert from 'node:assert/strict';
import { readFileSync,writeFileSync,mkdirSync } from 'node:fs';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';
import { renderToEpub } from '../../packages/postext-epub/dist/index.js';
const require = createRequire(new URL('../../packages/postext-cli/package.json', import.meta.url));
const load = name => import(pathToFileURL(require.resolve(name)).href);
const p = await load('postext');
const shaping = await load('postext/shaping');
const pdf=await load('postext-pdf');
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
await shaping.measureWithFontFiles({});
const readings=process.argv.includes('--readings');
const parts=process.argv.includes('--parts');
const smoke=process.argv.includes('--smoke');
const words=process.argv.includes('--word-ends'),labels=process.argv.includes('--code-labels');
const separate=words||labels;
const file=separate?'../../packages/postext-cli/fonts/EBGaramond-400.ttf':readings?'../../packages/postext-pdf/src/__tests__/fixtures/cjk/noto-serif-jp-vertical.ttf':'../../apps/web/public/fonts/Lora-Regular.ttf';
const face=new Uint8Array(readFileSync(new URL(file,import.meta.url)));
const faces=new Map(separate?[
  ['EB Garamond',face],
  ['Open Sans',new Uint8Array(readFileSync(new URL('../../packages/postext-cli/fonts/OpenSans-400.ttf',import.meta.url)))],
  ['Noto Serif JP',new Uint8Array(readFileSync(new URL('../../packages/postext-pdf/src/__tests__/fixtures/cjk/noto-serif-jp-vertical.ttf',import.meta.url)))],
]:[]);
const resolve=family=>faces.get(family)??face;
if(separate){
  faces.set('serif',face);
  faces.set('monospace',faces.get('Open Sans'));
}
for(const family of (separate?faces.keys():readings?['Noto Serif JP','EB Garamond','Open Sans','serif','monospace']:['Lora','EB Garamond','Open Sans',...parts?['serif','monospace']:[]])){
  for(const weight of [400,600,700])for(const style of ['normal','italic'])
    shaping.noteMeasuredFace(family,weight,style,resolve(family));
}
const fields=process.argv.includes('--fields');
const input=words?'word-ends.json':labels?'code-labels.json':parts?'part-book.json':readings?'reading-book.json':fields?'fields-book.json':process.argv.includes('--initials')?'initial-book.json':'contents-book.json';
const v=JSON.parse(readFileSync(new URL(input,import.meta.url),'utf8'));
if(readings&&process.argv.includes('--vertical')) v.config.layout.writingMode='vertical-rl';
const {title,identifier,language,markdown}=v;
const date=new Date(v.date),metadata={title,identifier,language,modified:date};
const results=[];
const out=process.argv[2];
mkdirSync(out);
for(const [profile,conformance] of [['ua1',v.config.pdfGeneration.conformance],['ua2',['pdfa-4','pdfua-2']]]){
  const config={...v.config,pdfGeneration:{conformance}};
  const doc=p.buildDocument({markdown,metadata:{title,identifier}},config);
  const links=doc.blocks.filter(b=>b.tocEntry).map(b=>[b.pageIndex,b.lines.map(l=>l.text).join(' '),b.tocEntry.pageIndex]);
  const initials=doc.blocks.flatMap(({dropCap:c,pageIndex})=>c?[[pageIndex,c.word,c.wordRest,c.hang?.text??'',c.text,c.lines,c.sink]]:[]);
  const positions=fields?doc.blocks.flatMap(b=>(b.lines??[]).flatMap(l=>{
    let x=0;
    return (l.segments??[]).flatMap((s,i,a)=>{
      const start=x;
      x+=s.width;
      const next=a[i+1];
      return s.tab?[[b.pageIndex,s.tab.align,s.tab.at,start,x+(next?.leader?next.width+(a[i+2]?.labelTab?a[i+2].width:0):0),
        next?.leader?[next.leader,next.text,x,next.width]:null]]:[];
    });
  })):null;
  const data=[];
  for(const [name,run] of [
    ['book.html',()=>p.renderHtmlBook([doc],{title,lang:language,mode:'multi',faces:[],pictureUrl:()=>undefined})],
    ['flow.epub',()=>renderToEpub([doc],{metadata,layout:'reflowable'})],
    ['fixed.epub',()=>renderToEpub([doc],{metadata,layout:'fixed'})],
    ['book.pdf',()=>pdf.renderToPdf(doc,{fontProvider:async family=>resolve(family).slice(),date})],
  ]){
    if(profile==='ua2'&&name!=='book.pdf')continue;
    let first;
    const ms=[];
    for(let i=smoke?0:-5;i<(smoke?1:101);++i){
      const t=performance.now();
      const bytes=await run();
      const elapsed=performance.now()-t;
      if(i>=0)ms.push(elapsed);
      const b=Buffer.from(bytes);
      if(!first){first=b;writeFileSync(join(out,profile+'-'+name),b,{flag:'wx'})}
      assert(first.equals(b),'non-deterministic '+name);
    }
    ms.sort((a,b)=>a-b);
    data.push({name,bytes:first.length,...(smoke?{}:{p50:ms[50],p95:ms[95],p99:ms[99]})});
  }
  results.push({profile,pages:doc.pages.length,links,data,...(initials.length?{initials}:{}),...(fields?{positions}:{})});
}
console.log(JSON.stringify({version:p.POSTEXT_VERSION,engine:p.activeEngineKind(),node:process.version,n:smoke?0:101,warmup:smoke?0:5,unit:'ms',results},null,2));
