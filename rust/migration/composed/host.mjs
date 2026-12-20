// Compare the reference independently from the new Rust implementations.
// Each invocation writes temporary traces. Only digests and raw timings
// are retained in the repository.
import {context,inputs,additional} from './cases.mjs';
import {join} from 'node:path';
import {mkdirSync,appendFileSync} from 'node:fs';
import {page8Fixture} from '../../../packages/postext/src/__tests__/composed/fixtures/page8.ts';
import {strict as assert} from 'node:assert';
import {readFileSync,writeFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
import {createHash} from 'node:crypto';
const root=new URL('../../../',import.meta.url);
const require=createRequire(new URL('packages/postext-idml/package.json',root));
const load=name=>import(pathToFileURL(require.resolve(name)).href);
const early=performance.now();
const p=await load('postext');
const shaping=await load('postext/shaping');
const backend=p.activeEngineKind();
assert.equal(backend,process.env.POSTEXT_ENGINE);
const missing=new Set();
await shaping.measureWithFontFiles({onUnmeasuredFont:font=>missing.add(font)});
for(const [family,prefix] of [['EB Garamond','EBGaramond'],['Open Sans','OpenSans']]){
  for(const suffix of ['400','400i','700','700i',...(prefix==='OpenSans'?['600']:[])]){
    const data=readFileSync(new URL('packages/postext-cli/fonts/'+prefix+'-'+suffix+'.ttf',root));
    shaping.noteMeasuredFace(family,parseInt(suffix),suffix.endsWith('i')?'italic':'normal',data);
  }
}
const initMs=performance.now()-early;
const [out,...flags]=process.argv.slice(2);
if(!out)throw Error('Usage: host.mjs NEW-DIRECTORY [--smoke] < files.txt');
mkdirSync(out);
const smoke=flags.includes('--smoke');
const count=smoke?2:101;
const idml=await import(new URL('packages/postext-idml/dist/index.js',root));
const {openBundleZip,readBundle}=await load('postext/bundle');
const hash=data=>createHash('sha256').update(data).digest('hex');
const clean=v=>JSON.stringify(v,(_,val)=>{
  if(val instanceof Map)return [...val];
  if(val instanceof Uint8Array)return {sha256:hash(val),length:val.length};
  if(typeof val==='number')assert.ok(Number.isFinite(val));
  return val;
});
const file=name=>join(out,name);
const save=(name,value)=>appendFileSync(file(name+'.ndjson'),clean(value)+'\n');
const corpus=[...inputs,...['es','en'].map(l=>({key:'school-'+l,...page8Fixture(l)}))];
const baselines=JSON.parse(readFileSync(new URL('../baseline/idml/read-'+backend+'.json',import.meta.url)));
for(const [key,f] of Object.entries(baselines.fixtures)){
  const bytes=new Uint8Array(readFileSync(new URL(f.source,root)));
  assert.equal(hash(bytes),f.sha256);
  const {config,chapters,resources}=idml.idmlToPostext(idml.readIdml(bytes),{layout:'pages'});
  for(const [i,{markdown}]of chapters.entries())corpus.push({key:'idml-'+key+'-'+i,config,markdown,resources});
}
for(const path of readFileSync(0,'utf8').trim().split('\n').filter(Boolean)){
  const zip=openBundleZip(readFileSync(new URL(path,root)));
  const {config,chapters,resources}=await readBundle(zip.manifest,zip.readFile);
  if(!config?.pageTemplates?.length)continue;
  for(const [i,{markdown}]of chapters.entries())if(/^::::page/m.test(markdown)){
    corpus.push({key:path+'#'+i,config,markdown,resources});
  }
}
function view(d){
  const blocks=new Map(d.blocks.map(b=>[b.id,b]));
  const lines=b=>b?.lines.map(l=>[l.text,l.sourceStart,l.sourceEnd,l.bbox,l.baseline,!!l.hyphenated])??[];
  const items=parts=>parts.filter(o=>o.kind==='frame').map(o=>o.frame.id);
  const pages=d.pages.map(page=>{
    const {index,width,height,contentArea,pageLabel,composed:c}=page;
    const sheet={index,width,height,contentArea,pageLabel};
    if(!c)return sheet;
    const painted=p.composedPaintOrder(page);
    const frames=c.frames.map(f=>{
      const {id,name,rect,rotate,layer,scale,overflowPx,styleId,configPath,sourceStart,sourceEnd,continuedFrom,continuesTo}=f;
      const content=f.blockIds.map(key=>{
        const b=blocks.get(key);
        return {id:key,type:b?.type,box:b?.bbox,start:b?.sourceStart,end:b?.sourceEnd,lines:lines(b)};
      });
      const hit=p.sourceAt(d,index,rect.x+rect.width/2,rect.y+rect.height/2);
      return {id,name,rect,rotate,layer,scale,overflowPx,styleId,configPath,sourceStart,sourceEnd,continuedFrom,continuesTo,
        content,center:hit.map(r=>[r.level,r.id,r.source])};
    });
    const {template,fenceIndex,role,attrs,attrSources,configPath,sourceStart,sourceEnd,log}=c;
    return {...sheet,template,fenceIndex,role,attrs,attrSources,configPath,sourceStart,sourceEnd,log,
      frames,paint:items(painted),read:items(p.composedReadingOrder(painted))};
  });
  return {pages,config:d.configWarnings??[],warnings:d.contentWarnings??[]};
}
const summary={};
function templates(config,pages=[]){
  const result=[];
  for(const id of new Set((config.pageTemplates??[]).map(t=>t.id).concat(['#absent']))){
    for(const options of [{},{parity:'recto'},{parity:'verso'},{parity:'recto',spread:true}]){
      const t=p.resolvePageTemplate(config,id,options);
      result.push({id,options,value:t??null,
        geometry:t?[...p.templateFrameRects(t,context)]:[],order:t?p.composedOrder(t):[]});
    }
  }
  for(const page of pages.filter(page=>page.modules.length)){
    const id=page.template;
    const options={modules:page.modules.map(({fence:{name,template}})=>({name,template}))};
    const t=p.resolvePageTemplate(config,id,options);
    result.push({id,options,value:t??null,geometry:t?[...p.templateFrameRects(t,context)]:[],order:t?p.composedOrder(t):[]});
  }
  return {values:result,warnings:p.validatePageTemplates(config),labels:p.resolveLabelStyles(config.labelStyles)};
}
for(const {key,config,markdown,resources=[]}of corpus){
  missing.clear();
  const sourcePages=p.composedPages(p.parseMarkdown(markdown));
  const parsed={pages:sourcePages,warnings:p.checkComposedSlots(sourcePages,config)};
  const projection=templates(config,sourcePages);
  const doc=p.buildDocument({markdown,resources},config);
  const layout=view(doc);
  const frames=layout.pages.flatMap(s=>s.frames??[]);
  // readBundle records a wall-clock timestamp on imported resources.
  // Omit just these two fields. The original objects go to buildDocument.
  const source={key,config,markdown,resources:resources.map(({createdAt,updatedAt,...r})=>r)};
  save('inputs',source);
  save('expected',{key,projection,parsed,layout});
  summary[key]={inputHash:hash(clean(source)),parseHash:hash(clean(parsed)),queries:projection.values.length,templateHash:hash(clean(projection)),layoutHash:hash(clean(layout)),
    pages:layout.pages.length,frames:frames.length,lines:frames.flatMap(f=>f.content.flatMap(b=>b.lines)).length,
    missing:[...missing].sort()};
}
const probes=additional.map(config=>({config,reference:templates(config)}));
for(const probe of probes)save('probes',probe);
const extra={count:probes.length,hash:hash(clean(probes)),queries:probes.reduce((n,r)=>n+r.reference.values.length,0)};
writeFileSync(file('context.json'),clean(context));
const bench={};
function series(name,work){
  const values=[];
  let output;
  for(let i=0;i<5+count;i++){
    const t=performance.now();
    output=work(i);
    const ms=performance.now()-t;
    if(i>=5)values.push(+ms.toFixed(6));
  }
  bench[name]=values;
  return output;
}
const fixture=page8Fixture('es');
const cfg=fixture.config;
const id=cfg.pageTemplates[0].id;
const distinct=Array.from({length:count+5},()=>structuredClone(cfg));
const blocks=p.parseMarkdown(fixture.markdown);
const pages=p.composedPages(blocks);
series('slots',()=>p.composedPages(blocks));
series('checkSlots',()=>p.checkComposedSlots(pages,cfg));
const t=series('resolve',i=>p.resolvePageTemplate(distinct[i],id,{parity:'recto'}));
series('hit',()=>p.resolvePageTemplate(cfg,id,{parity:'recto'}));
series('geometry',()=>p.templateFrameRects(t,context));
series('validate',()=>p.validatePageTemplates(cfg));
const size=20;
const story=Array.from({length:size},(_,i)=>fixture.markdown.replace('Retos del planeta','Tema '+(i+1)));
const edited=[...story];
edited[9]=edited[9].replace('El dinero nos deja','El dinero, que tanto cuesta ganar con el trabajo de cada día, nos deja');
assert.notEqual(edited[9],story[9]);
const base=story.join('\n');
const versions=[base,edited.join('\n')];
const content=(markdown,cache)=>p.buildDocument({markdown,resources:fixture.resources},cfg,cache);
const doc=series('build',()=>content(base));
const cache=p.createMeasurementCache();
content(base,cache);
series('edit',i=>content(versions[(i+1)%2],cache));
const target=doc.pages.find(page=>page.composed?.fenceIndex===9);
assert(target);
const {x,y,width,height}=target.composed.frames[0].rect;
series('source',()=>p.sourceAt(doc,target.index,x+width/2,y+height/2));
const stats={backend,version:process.version,initMs,count,extra,corpus:summary,
  exercise:{pages:doc.pages.length,bytes:Buffer.byteLength(base),changed:Buffer.byteLength(versions[1]),bench},
  peakKiB:process.resourceUsage().maxRSS};
writeFileSync(file('results.json'),clean(stats)+'\n');
console.log(backend,corpus.length,doc.pages.length,stats.peakKiB);
