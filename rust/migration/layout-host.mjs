// Measure the public layout API with explicit font bytes. The engine is
// independent of this maintenance tool and never runs it.
import * as notes from './notes.mjs';
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
import { createInterface } from 'node:readline';
const require = createRequire(new URL('../../packages/postext-cli/package.json', import.meta.url));
const load = name => import(pathToFileURL(require.resolve(name)).href);
const p = await load('postext');
const shaping = await load('postext/shaping');
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
const missing = new Set();
await shaping.measureWithFontFiles({ onUnmeasuredFont: font => missing.add(font) });
for (const [family,prefix] of [['EB Garamond','EBGaramond'],['Open Sans','OpenSans']]) {
  const variants = ['400','400i','700','700i'];
  if (prefix === 'OpenSans') variants.push('600');
  for (const suffix of variants) {
    const bytes = readFileSync(new URL('../../packages/postext-cli/fonts/'+prefix+'-'+suffix+'.ttf',import.meta.url));
    shaping.noteMeasuredFace(family,parseInt(suffix),suffix.endsWith('i')?'italic':'normal',bytes);
  }
}
if (process.argv[2]?.startsWith('--defaults')) {
  const defaults = p.buildDocument({markdown:'x'},{}).config;
  const target = new URL('../crates/engine/data/defaults.json',import.meta.url);
  const bytes = Object.entries(defaults).map(([k,v])=>'  '+JSON.stringify(k)+': '+JSON.stringify(v)).join(',\n');
  const data = '{\n'+bytes+'\n}\n';
  if (process.argv[2]==='--defaults-write') writeFileSync(target,data);
  else assert.equal(readFileSync(target,'utf8'),data,'defaults changed, review before porting');
  process.exit(0);
}
const base = {layout:{layoutType:'single'}, bodyText:{fontFamily:'EB Garamond',hyphenation:{enabled:false}}};
const paragraph = 'The text of a short paragraph, measured from the supplied font. A paragraph must find the right breaks and fit its column. ';
const long = paragraph.repeat(6).trim();
const cases = [
  ['host','Page 1. The text of a short paragraph, measured from the supplied font.\n\nOne word changes here.\n\n:::pagebreak\n\nPage 2. The text of a short paragraph, measured from the supplied font.\n\nOne word changes here.',base],
  ['plain',long,base],
  ['default',long,{}],
  ['rich','One *word* changes here. This is **bold**.\n\nHere is ***another***. '+long,base],
  ['headings','# Heading\n\nOne *word* changes here. This is **bold**.\n\n## Second heading\n\nThis one works.\n\n:::pagebreak\n\nLast.',base],
  ['page-parity','# Open\n\nText.\n\n# Close\n\nMore text.',base],
  ['hyphenated',('Handwriting typography internationalization biographies necessarily demonstrates publication and monographs. ').repeat(8).trim(),{}],
  ['accents',('La tipografía es el arte de componer textos con precisión. La composición también requiere un buen equilibrio. ').repeat(5).trim(),{locale:'es',bodyText:{hyphenation:{locale:'es'}}}],
  ['soft','A long manuscript with a dis\u00adcretionary hyphen. '.repeat(8).trim(),base],
  ['compound','A well-known example of a long-enough phrase with multi-part names. '.repeat(10).trim(),base],
  ['quotes','> The book with **a quotation**.\n> It continues.\n\nOrdinary text.',base],
  ['lists','- The first\n- The second\n\n1. A title\n2. A value\n\nDone.',base],
  ['explicit-lines','The first line.  \nSecond line.\n\nNext.',base],
  ['columns',Array.from({length:24},(_,i)=>(i+1)+' '+paragraph.trim()).join('\n\n'),{}],
  ['pages',Array.from({length:24},(_,i)=>(i+1)+' '+long).join('\n\n'),base],
  ['balanced',Array.from({length:6},(_,i)=>'Paragraph '+(i+1)+'.').join('\n\n'),{}],
  ...['left','right','center','justify'].map(textAlign=>['align-'+textAlign,long,{layout:base.layout,bodyText:{textAlign}}]),
  ['narrow', long, {layout:base.layout,page:{width:{value:8,unit:'cm'},height:{value:10,unit:'cm'}},bodyText:{firstLineIndent:{value:0,unit:'em'}}}],
  ['spacing',long+'\n\nAn ending.',{layout:base.layout,bodyText:{fontSize:{value:10,unit:'pt'},lineHeight:{value:1.35,unit:'em'},paragraphSpacing:{value:6,unit:'pt'}}}],
];
const px = v=>Math.round(v*100);
const box = r=>[px(r.x),px(r.y),px(r.width),px(r.height)];
function project(result) {
  return {
    pages:result.pages.map(pg=>[px(pg.width),px(pg.height),pg.pageLabel]),
    lines:result.blocks.flatMap(b=>b.lines.map(l=>[b.pageIndex,b.columnIndex,l.text,l.sourceStart,l.sourceEnd,...box(l.bbox),px(l.baseline),!!l.hyphenated])),
    content:result.blocks.map(b=>[b.pageIndex,b.columnIndex,b.type,b.contentIndex,...box(b.bbox)]),
    spacing:result.blocks.flatMap(b=>b.lines.map(l=>[l.justifiedSpaceRatio == null? null:Math.round(l.justifiedSpaceRatio*1e6),px(l.letterSpacingPx??0)])),
  };
}
function interactions(doc, markdown) {
  const edges=[], ranges=[], points=[];
  for (const b of doc.blocks) for (const l of b.lines) {
    const a=l.sourceStart, z=l.sourceEnd;
    if (a == null || z == null) throw new Error('an authored line lost its source');
    const stops = new Set([a,a+1,a+Math.floor((z-a)*.25),a+Math.floor((z-a)/2),z-1,z]);
    for (const offset of stops) {
      if (offset<a || offset>z || /^[\uDC00-\uDFFF]/u.test(markdown.slice(offset))) continue;
      const affinity=offset===z?'upstream':'downstream';
      const edge=p.caretRect(doc,offset,{affinity});
      let hit=null;
      if (edge) {
        const {from,to,pageIndex}=edge;
        hit=p.caretAt(doc,pageIndex,(from.x+to.x)/2,(from.y+to.y)/2)?.offset??null;
      }
      points.push(edge&&[(edge.from.x+edge.to.x)/2,(edge.from.y+edge.to.y)/2]);
      const moved=action=>p.moveCaret(doc,markdown,{offset,affinity},action).offset;
      edges.push([offset,affinity,edge&&[edge.pageIndex,px(edge.from.x),px(edge.from.y),px(edge.to.x),px(edge.to.y)],
        hit,moved('previous'),moved('next')]);
    }
    const rects=p.rangeRects(doc,{start:a,end:z});
    ranges.push([a,z,rects.map(r=>[r.pageIndex,...box(r.rect)])]);
  }
  return {edges,ranges,points};
}
function paint(doc) {
  const text=[], rules=[];
  const context=new OffscreenCanvas(1,1).getContext('2d');
  const options=process.argv[2]==='--paint-measured' ? {measure:(text,font)=>{
    context.font=font;
    return context.measureText(text).width;
  }} : {};
  for (const page of doc.pages) for (const item of p.pageDisplayList(doc,page.index,options).items) {
    if (item.kind==='rule') {
      rules.push([page.index,px(item.x1),px(item.y1),px(item.x2),px(item.y2),px(item.widthPx),item.color.toLowerCase()]);
      continue;
    }
    assert.equal(item.kind,'text');
    for (const l of item.lines) {
      if (!l.text) continue;
      const runs=[];
      for (const r of l.runs) {
        const font=/^(italic )?(\d+) ([\d.]+)px (.*)$/.exec(r.fontString);
        assert(font,r.fontString);
        const style=[font[4],Number(font[2]),!!font[1],px(Number(font[3])),r.color.toLowerCase()];
        const last=runs.at(-1);
        if (last && last.key===JSON.stringify(style) && Math.abs(last.x+last.width-r.x)<.001) {
          last.width+=r.width;
          last.text+=r.text;
        } else runs.push({key:JSON.stringify(style),style,x:r.x,width:r.width,text:r.text});
      }
      const role=['header','footer'].includes(item.role)?'furniture':item.role;
      text.push([page.index,role,l.text,px(l.baseline),runs.map(r=>[r.text,px(r.x),px(r.width),...r.style])]);
    }
  }
  return {text,rules};
}
function run(id,markdown,config) {
  missing.clear();
  const t = performance.now();
  const result = p.buildDocument({markdown},config);
  const ms = performance.now() - t;
  const reference = process.argv[2]==='--notes' ? notes.project(result) : project(result);
  if (process.argv[2]==='--paint'||process.argv[2]==='--paint-measured') reference.paint=paint(result);
  if (process.argv[2]==='--listings-ink') {
    reference.ink=result.blocks.flatMap(b=>b.lines.filter(l=>l.codeLine).map(l=>
      (l.segments??[]).filter(s=>s.text).map(s=>[
        s.text,px(s.width),s.bold?700:400,!!s.italic,(s.color??config.codeStyle.color.hex).toLowerCase()
      ])
    ));
  }
  if (process.argv[2]==='--stdin' && process.argv.includes('--column-warnings')) {
    reference.columnWarnings=(result.configWarnings??[]).filter(w=>w.kind==='columnCountClamped').map(w=>[w.kind,p.formatWarning(w)]);
  }
  if (process.argv[2]==='--interaction') reference.interaction=interactions(result,markdown);
  console.log(JSON.stringify({id,markdown,config,reference,missing:[...missing]}));
  console.error(JSON.stringify({id,ms,lines:reference.lines.length,pages:result.pages.length,missing:[...missing]}));
}
if(process.argv[2]?.startsWith('--listings')){
  const {listings}=await import('./listings.mjs');
  listings(p,shaping,run,process.argv[2].endsWith('-bench'));
}else if(process.argv[2]?.startsWith('--citation-pages')){
  const {cases}=await import('./citation-pages.mjs');
  const c=await load('postext-citeproc');
  p.registerCitationEngine(c.createCiteprocEngine({styles:c.STYLES,locales:c.LOCALES}));
  for(const args of cases)run(...args);
  if(process.argv[2].endsWith('-bench')){
    for(const [id,markdown,config] of cases){
      const samples=[];
      let pages,lines;
      for(let i=0;i<101;i++){
        const start=performance.now();
        const doc=p.buildDocument({markdown},config);
        const ms=performance.now()-start;
        pages=doc.pages.length;
        lines=doc.blocks.reduce((n,b)=>n+b.lines.length,0);
        samples.push(+ms.toFixed(6));
      }
      console.error(JSON.stringify({id,pages,lines,samples}));
    }
  }
  p.registerCitationEngine(undefined);
}else if(process.argv[2]?.startsWith('--floats')){
  const floats=await import('./floats.mjs');
  floats.run(p,process.argv[2]==='--floats-bench');
} else if(process.argv[2]==='--boxes'){
  const {cases}=await import('./containers.mjs');
  for(const args of cases) run(...args);
} else if(process.argv[2]?.startsWith('--preflight')) {
  const preflight=await import('./preflight.mjs');
  preflight.run(p,process.argv[2]==='--preflight-bench');
} else if(['--notes-bench','--boxes-bench','--stdin-bench'].includes(process.argv[2])) {
  const cases=process.argv[2]==='--notes-bench'?notes.cases:
    process.argv[2]==='--boxes-bench'?(await import('./containers.mjs')).cases:[];
  if (process.argv[2]==='--stdin-bench') {
    for await (const line of createInterface({input:process.stdin})) {
      const {id,markdown,config}=JSON.parse(line);
      cases.push([id,markdown,config]);
    }
    assert.ok(cases.length);
  }
  const n=101, quantile=(a,p)=>a[Math.ceil(a.length*p)-1];
  const measurements=[];
  for(const [id,markdown,config] of cases){
    for(let i=0;i<5;i++) p.buildDocument({markdown},config);
    let elapsed=[];
    for(let i=0;i<n;i++){
      const start=performance.now();
      p.buildDocument({markdown},config);
      elapsed.push(performance.now()-start);
    }
    elapsed.sort((a,b)=>a-b);
    measurements.push({id,p50:quantile(elapsed,.5),p95:quantile(elapsed,.95),p99:quantile(elapsed,.99)});
  }
  console.log(JSON.stringify({version:p.POSTEXT_VERSION,engine:p.activeEngineKind(),node:process.version,n,unit:'ms',warmup:5,measurements},null,2));
} else if (process.argv[2]==='--stdin') {
  for await (const line of createInterface({input:process.stdin})) {
    const {id,markdown,config}=JSON.parse(line);
    run(id,markdown,config);
  }
} else for(const args of (process.argv[2]==='--notes'?notes.cases:cases)) run(...args);
