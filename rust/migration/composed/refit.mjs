// Compare independent instances with identical declarations and
// different content. A repeated grid can reuse its dependency order.
// A height, clipping decision or scale must reflect the current text.
import { capture } from './spacing.mjs';
import { cases as galleries } from './cells.mjs';

const px=value=>({value,unit:'px'});
const long='The valley follows the river all the way to the sea.';
const extended='Ash and birch grow by the shore. '+long;
export function cases(){
  const output=[];
  for(const paired of [false,true]){
    const gallery=galleries(paired);
    const kind=paired?'dense':'sparse';
    const add=(name,patch,three=false)=>{
      const row=structuredClone(gallery.find(r=>r.key===(three?'nested-three':'nested')));
      row.key=kind+'-'+name;
      const [page,unit]=row.config.pageTemplates;
      const grid=unit.groups[0],root=page.groups[0];
      const modules=row.markdown.split(':::module');
      patch({row,grid,root,frames:unit.frames,modules});
      row.markdown=modules.join(':::module');
      output.push(row);
    };
    add('original',()=>{});
    add('second',({modules})=>{modules[2]=modules[2].replace('Ash.',extended)});
    add('first',({modules})=>{modules[1]=modules[1].replace('Ash.',extended)});
    add('shrink',({modules})=>{modules[1]=modules[1].replaceAll(long,'Bay.')});
    add('variable',({modules})=>{modules[2]=modules[2].replaceAll(long,'Cape.').replace('Ash.',extended)});
    for(const n of [1,2,4,5])add('cols-'+n,({grid})=>{grid.columns=n});
    for(const height of [260,670,980,1210])add('cap-'+height,({root})=>{root.placement.size.height=px(height)});
    for(const rowAlign of ['start','center','end','stretch'])add('align-'+rowAlign,({grid,frames,modules})=>{
      grid.rowAlign=rowAlign;delete frames[0].height;
      modules[2]=modules[2].replace('By the shore.',long);
    });
    add('constrained',({frames})=>{frames[1].maxHeight=px(43)});
    add('change-order',({grid})=>{grid.repeat.frames=['photo','note','caption']},true);
    add('triple',({modules})=>{modules[2]=modules[2].replace('Place 2.',long)},true);
    add('shift',({grid,frames})=>{
      grid.columns=2;
      frames[1].placement.offset.y=px(-11);
    },true);
    add('above',({frames})=>{
      frames[1].placement.anchor.edge='top-left';
      frames[1].placement.offset.y=px(-33);
    });
    add('empty',({modules})=>{modules[1]=modules[1].replaceAll(long,'')});
  }
  return output;
}
export function run(p,src,assets){
  capture(p,assets,cases(),['sparse-original','sparse-triple','dense-first'],(view,doc)=>{
    view.pages.forEach((v,i)=>{
      const modules=doc.pages[i].composed?.modules;
      if(modules)v.modules=modules.map(({name,template,configPath,rect,attrs,attrSources})=>
        ({name,template,configPath,rect,attrs,attrSources}));
    });
  });
}
