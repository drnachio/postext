// Isolate package generation from composition. Emit only writer inputs,
// before frame grouping, style selection or any IDML transformation.
import {strict as assert} from 'node:assert';
import {mkdirSync,readFileSync,writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {asset,backend,encode,hash,p} from './controls.mjs';

const [frames,dest]=process.argv.slice(2);
if(!dest)throw Error('Usage: display.mjs FRAMES NEW-DIRECTORY');
mkdirSync(dest);
const controls=['native','wasm'].map(k=>JSON.parse(readFileSync(new URL('../baseline/compact-'+k+'.json',import.meta.url))).fixtures);
const fixtures={};
const block=({id,type,containerId,calloutPath,contentIndex,footnoteNote,bbox,callout,hidden})=>
  ({id,type,containerId,calloutPath,contentIndex,footnoteNote,bbox,styleId:callout?.styleId,hidden});
for(const name of Object.keys(controls[0])){
  const bytes=readFileSync(join(frames,name+'.pvdt')),source=hash(bytes);
  for(const c of controls)assert.equal(c[name].sha256,source);
  const doc=p.decodeCompactVdt(bytes);
  const bare={...doc,pages:doc.pages.map(page=>({...page,header:undefined,footer:undefined}))};
  const pages=doc.pages.map((v,i)=>{
    const sheet=p.pageDisplayList(doc,i);
    const furniture=(v.header||v.footer)&&!v.composed&&!v.flow&&!p.pageIsVertical(v);
    const start=furniture?p.pageDisplayList(bare,i).items.length:undefined;
    return {...sheet,area:p.pageIsVertical(v)?p.flowRectToPage(v,v.contentArea):v.flow?undefined:v.contentArea,
      columns:v.columns.map(({kind,bbox,band,forcedBreak,blocks})=>({kind,bbox,band,forcedBreak,blocks:blocks.map(block)})),
      floats:v.floats?.map(block),frames:v.composed?.frames,
      start,blocks:[...(v.header?.blocks??[]),...(v.footer?.blocks??[])].map(({bbox,kind,configPath,elementId})=>({bbox,kind,configPath,elementId}))};
  });
  const result=Buffer.from(encode({config:doc.config,binding:doc.binding,pages}));
  writeFileSync(join(dest,name+'.json'),result);
  fixtures[name]={source,...asset(result),pages:pages.length,items:pages.reduce((n,x)=>n+x.items.length,0)};
  console.error(backend,name,pages.length,result.length,hash(result).slice(0,12));
}
console.log(JSON.stringify({backend,runtime:process.version,fixtures}));
