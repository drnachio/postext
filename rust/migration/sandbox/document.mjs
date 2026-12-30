// A document as the comparison keeps it, the same for both engines.
import {createHash} from 'node:crypto';
import {load} from './host.mjs';
const {chapterLayoutFromDoc}=await load('postext-sandbox','book/pagination');
const sorted=(k,x)=>x&&typeof x==='object'&&!Array.isArray(x)?Object.fromEntries(Object.entries(x).sort(([a],[b])=>a<b?-1:a>b?1:0)):x;
export const sha=x=>createHash('sha256').update(x).digest('hex').slice(0,24);

/** `blocks` as the places of its blocks in the pages: the exporters and the
 *  editor read them in this order. 1.x gives the very objects of the pages or
 *  copies of them, so a block is found by its page and its name too. */
function placesOf(doc){
  const at=new Map(),named=new Map();
  const put=(b,p,place)=>{at.set(b,place);named.set(`${p} ${b.id}`,[b,place]);};
  doc.pages.forEach((page,p)=>{
    page.columns.forEach((c,i)=>c.blocks.forEach((b,j)=>put(b,p,`${p}.${i}.${j} ${b.type}`)));
    for(const b of page.floats??[])put(b,p,`${p} float ${b.type} ${b.resourceBlock?.resource?.id??b.lines?.[0]?.text?.trim()??''}`);
  });
  return doc.blocks.map(b=>{
    if(at.has(b))return at.get(b);
    const [same,place]=named.get(`${b.pageIndex} ${b.id}`)??[];
    return !same?`${b.pageIndex} elsewhere ${b.type}`:JSON.stringify(same)===JSON.stringify(b)?place:`${place}, not as in the page`;
  });
}

/** The lines of a document in a file: its settings the first time that they
 *  come, and the rest. `chapter`: what the paginator would keep of it. */
export function linesOf(key,doc,known,chapter){
  const {config,blocks:_,...tree}=doc,out=[];
  const text=JSON.stringify(config,sorted),name=sha(text);
  if(!known.has(name)){known.add(name);out.push(`{"config":"${name}","value":${text}}\n`);}
  let record=null;
  if(chapter){
    const {plan,continuation,...inputs}=chapter;
    // A chapter keeps no record before the ones before it have pages. Here it does.
    const {markdown:_m,continuationKey:_c,outlineKey:_o,...rest}=chapterLayoutFromDoc(doc,{...plan,paginated:true,continuation,continuationKey:'',outlineKey:''},inputs)??{};
    record=rest;
  }
  out.push(JSON.stringify({key,config:name,blocks:placesOf(doc),record,tree})+'\n');
  return out.join('');
}
