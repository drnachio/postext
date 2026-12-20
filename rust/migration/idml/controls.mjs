// Use the published interfaces and compare IDs instead of expanding
// repeated references to entire stories and spreads from the resolver.
import {strict as assert} from 'node:assert';
import {createHash} from 'node:crypto';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
export const root=new URL('../../../',import.meta.url);
export const require=createRequire(new URL('packages/postext-idml/package.json',root));
export const backend=process.env.POSTEXT_ENGINE;
const start=performance.now();
export const p=await import(pathToFileURL(require.resolve('postext')));
export const id=await import(new URL('packages/postext-idml/dist/index.js',root));
export const initMs=performance.now()-start;
assert.ok(['native','wasm'].includes(backend));
assert.equal(p.activeEngineKind(),backend);
export const hash=data=>createHash('sha256').update(data).digest('hex');
export const asset=data=>({length:data.byteLength,sha256:hash(data)});
export const encode=object=>JSON.stringify(object,(_,v)=>{
  if(v instanceof Map)return [...v];
  if(v instanceof Uint8Array)return asset(v);
  if(typeof v==='number')assert.ok(Number.isFinite(v));
  return v;
});
export const timer=(samples,iterations)=>(name,fn)=>{
  const series=samples[name]=[];
  let out;
  for(let i=0;i<iterations;i++){
    const t=performance.now();
    out=fn();
    series.push(+(performance.now()-t).toFixed(6));
  }
  return out;
};
function ordered(entry){
  return {story:entry.story.self,flags:entry.flags,
    frames:entry.frames.map(({item,spread,page,...rest})=>({
      item:item.self,spread:spread.self,page:page?.self,...rest,
    })),
    anchored:entry.anchored.map(({entry:child,item,...rest})=>({item:item.self,...rest,entry:ordered(child)}))};
}
export function geometry(doc){
  return [...id.itemIndex(doc)].map(([key,at])=>{
    const {spread,page,...location}=id.locatedGeometry(at)??{};
    return {key,spread:spread?.self,page:page?.self,...location,parents:at.parents.map(x=>x.self),
      text:id.textContentBox(at.item,id.locatedGeometry(at)),columns:id.textColumns(at.item),
      crop:id.graphicCrop(at.item)};
  });
}
export function styles(doc){
  return Object.fromEntries(Object.entries(doc.styles).map(([kind,table])=>[
    kind,[...table].map(([key,style])=>({
      key,path:id.stylePath(style),chain:id.styleChain(doc,kind,key).map(s=>s.self),
      props:id.computeStyle(doc,kind,key),
    })),
  ]));
}
export function formats(doc){
  return [...doc.stories].map(([key,story])=>({
    key,text:id.plainText(story.paragraphs),
    paragraphs:story.paragraphs.map(para=>({
      paragraph:id.paragraphFormat(id.paragraphProps(doc,para)),
      runs:para.runs.map(run=>id.characterFormat(id.runProps(doc,para,run))),
    })),
  }));
}
export const order=doc=>id.readingOrder(doc).map(ordered);
export const colours=doc=>[...doc.swatches.keys()].map(key=>({
  key,full:id.resolveColour(doc,key),half:id.resolveColour(doc,key,50),
}));
