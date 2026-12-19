// Resolve the shipped locale tables once. Generate inputs, never goldens.
import { readFileSync,writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
import assert from 'node:assert/strict';
const require=createRequire(new URL('../../packages/postext-cli/package.json',import.meta.url));
const p=await import(pathToFileURL(require.resolve('postext')).href);
const dir=new URL('../crates/engine/data/',import.meta.url);
const tags=Object.keys(JSON.parse(readFileSync(new URL('resource-types.json',dir)))).filter(k=>k!=='colorPalette');
const data=Object.fromEntries(tags.map(locale=>{
  const {chapter,section,page}=p.resolveCrossRefsConfig({},locale);
  return [locale,{chapter,section,page}];
}));
const contents=JSON.stringify(data,null,2)+'\n';
const path=new URL('cross-references.json',dir);
if(process.argv[2]==='--write')writeFileSync(path,contents,{flag:'wx'});
else assert.equal(readFileSync(path,'utf8'),contents,'review locale table changes before porting');
const body = 'See :ref{id="root"} and :ref{id="sec:river"}.';
function emit(id,markdown,settings={}){
  const config={layout:{layoutType:'single'},header:{elements:[]},footer:{elements:[]},bodyText:{hyphenation:{enabled:false}},
    headings:{levels:[{level:1,numberingTemplate:'{1}.'},{level:2,numberingTemplate:'{1}.{2}'}]},...settings};
  console.log(JSON.stringify({id,markdown,config}));
}
for (const locale of ['en','es','de','fr','pt','it','nl','ca','nb','pl','sv','tr','cs','fi','is','ro']) {
  emit(locale,'# Book {#root}\n\n## River {#river}\n\n'+body+'\n\n:ref{id="root" style=page} and :ref{id="river" style=pageNumber}.',{locale});
}
for(const style of ['number','page','pageNumber','title','default']){
  const refs=['root','river','name'].map(k=>':ref{id="'+k+'" style="'+style+'"}').join(' / ');
  emit('explicit-'+style,'# Chapter {#root}\n\n'+refs+'\n\n:::pagebreak\n\n## Rivers {#river}\n\nThe [Delta]{#name}.');
  if(style!=='pageNumber')emit('default-'+style,'# Chapter {#root}\n\n'+body+'\n\n:::pagebreak\n\n## Rivers {#river}',{crossRefs:{defaultStyle:style}});
}
for(const change of ['upper','lower','capitalize']){
  emit('case-'+change,'# Book {#root}\n\n## River {#river}\n\nSee :ref{id="root" case="'+change+'"} and :ref{id="river" case="'+change+'"}.');
}
emit('override','# Book {#root}\n\n## River {#river}\n\n'+body,{crossRefs:{chapter:'Part {n}',section:'Paragraph'}});
emit('unnumbered','# Book {#root}\n\n## River {#river}\n\n'+body,{headings:{levels:[{level:1,numberingTemplate:''},{level:2,numberingTemplate:''}]}});
emit('worded','# Book {#root}\n\n## River {#river}\n\n'+body,{headings:{levels:[{level:1,numberingTemplate:'Part {1}.'},{level:2,numberingTemplate:'Section {1}.{2}:'}]}});
