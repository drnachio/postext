// Read the actual repository archives in their default locale. The
// existence of an enabled slot alone does not demonstrate its use.
import {readFileSync} from 'node:fs';
import {p,load,hash,missing,signature,openings} from './faces.mjs';
const {openBundleZip,readBundle,buildBundle}=await load('bundle/index');
const root=new URL('../../../',import.meta.url);
function declarations(cfg){
  const on=entry=>entry?.advancedDesign?.enabled===true;
  const levels=(cfg?.headings?.levels??[]).filter(on);
  const named=(cfg?.headingStyles??[]).filter(on);
  const designs=[...levels,...named].map(e=>e.advancedDesign);
  return {levels:levels.length,named:named.length,minimum:designs.filter(d=>d.minHeight).length,
    elements:designs.flatMap(d=>d.slot?.elements?.map(e=>e.kind)??[])};
}
function observe(doc){
  const bands=[];
  for(const {page,column,level,style,owner,advanced,slot,block}of openings(doc)){
    bands.push({page,column,level,style,advanced,owner,source:[block.sourceStart,block.sourceEnd],
      height:slot.bbox.height,kinds:slot.blocks.map(b=>b.kind)});
  }
  return {sheets:doc.pages.length,settled:doc.converged,bands};
}
for(const key of readFileSync(0,'utf8').split('\0').filter(Boolean)){
  if(!/^[^/]+\/.*\.postext$/.test(key)||key.split('/').includes('..'))throw Error(key);
  const row={key,faces:signature};
  try{
    const archive=readFileSync(new URL(key,root));
    row.file=hash(archive);
    const {manifest,readFile}=openBundleZip(archive);
    row.declared=declarations(manifest.config);
    if(row.declared.levels+row.declared.named>0){
      const bundle=await readBundle(manifest,readFile);
      missing.clear();
      const documents=buildBundle(bundle,{cache:p.createMeasurementCache()});
      row.chapters=documents.map(observe);
      row.missing=[...missing].sort();
    }
  }catch(e){row.error=String(e.message)}
  console.log(JSON.stringify(row));
}
