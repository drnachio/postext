// Public 1.x resource lookup and physical line boxes. Field-local
// grapheme edges are a native extension. A segment hit is coarser.
import {mediaStoriesForTables,cellStories,ruleStories} from './word-tables.mjs';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
const require=createRequire(new URL('../../packages/postext-cli/package.json',import.meta.url));
const load=id=>import(pathToFileURL(require.resolve(id)).href);
const p=await load('postext'),shaping=await load('postext/shaping');
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
const font=new Uint8Array(readFileSync(new URL('../../apps/web/public/fonts/Lora-Regular.ttf',import.meta.url)));
await p.initMathEngine();
const missing=new Set();
await shaping.measureWithFontFiles({onUnmeasuredFont:f=>missing.add(f)});
for(const family of ['Lora','EB Garamond','Open Sans','Source Code Pro','Courier New','monospace'])
  for(const weight of [400,600,700])for(const style of ['normal','italic'])
    shaping.noteMeasuredFace(family,weight,style,font);
const pt=value=>({value,unit:'pt'});
const defaults={locale:'en-us',layout:{layoutType:'single'},
  page:{width:pt(300),height:pt(400),margins:{top:pt(24),bottom:pt(24),left:pt(24),right:pt(24)}}};
const stories=[...mediaStoriesForTables,...cellStories,...ruleStories];
const g=await load('postext/geometry');
const bench=process.argv.includes('--bench');
const round=n=>Math.round(n*1e6)/1e6;
const box=r=>[r.x,r.y,r.width,r.height].map(round);
const timed=new Set(['tbl-body','tbl-markup','tbl-matrix','tbl-group','tbl-tall']);
let lines=0,hits=0,carets=0;
for(const {id,chapters,resources,config:settings} of stories){
  const config={...defaults,...settings};
  const doc=p.buildDocument({markdown:chapters[0].markdown,resources},config);
  const items=[],points=[];
  for(const page of doc.pages){
    for(const block of g.resourceBlocksOnPage(doc,page.index)){
      const r=block.resourceBlock;
      const key=r.resource.id;
      if(!resources.some(x=>x.id===key))continue;
      const fields=[];
      function field(name,value,rows){
        if(!rows?.length||typeof value!=='string')return;
        const placed=[];
        for(const row of rows){
          const b=row.bbox;
          const x=b.x+b.width/2,y=b.y+b.height/2;
          const pageBox=p.resourceBlockRectToPage(r,b);
          const target=g.segmentInResourceLines(rows,x,y);
          const px=pageBox.x+pageBox.width/2,py=pageBox.y+pageBox.height/2;
          if(target)hits++;
          const caret=g.caretAt(doc,page.index,px,py);
          if(caret)carets++;
          placed.push({text:row.text,bounds:box(pageBox),baseline:round(row.baseline),hit:target?.text??null,chapterCaret:caret?.offset??null});
          points.push({r,page:page.index,px,py,x,y,rows});
          lines++;
        }
        fields.push({name,value,lines:placed});
      }
      field("caption",r.resource.caption,r.captionLines);
      field("note",r.resource.note,r.noteLines);
      for(const c of r.table?.cells??[]){
        const value=r.resource.table.model.rows[c.row]?.[c.col]?.content;
        field("cell:"+c.row+":"+c.col,value,c.lines);
      }
      items.push({page:page.index,id:key,fields});
    }
  }
  if(!bench){
    console.log(JSON.stringify({id,chapters,config,resources,items}));
    continue;
  }
  if(!timed.has(id)||!points.length)continue;
  const repeat=64;
  let check=0;
  const time=fn=>{
    const us=[];
    for(let i=0;i<106;i++){
      const start=performance.now();
      for(let j=0;j<repeat;j++)for(const point of points)check+=Number(!!fn(point));
      if(i>=5)us.push(1000*(performance.now()-start)/(repeat*points.length));
    }
    us.sort((a,b)=>a-b);
    return [us[50],us[95],us[99]];
  };
  const lookup=time(q=>g.findResourceLocation(doc,q.r.resource.id));
  const segment=time(q=>g.segmentInResourceLines(q.rows,q.x,q.y));
  const chapterCaret=time(q=>g.caretAt(doc,q.page,q.px,q.py));
  console.log(JSON.stringify({id,points:points.length,n:101,unit:'us',lookup,segment,chapterCaret,check}));
}
console.error(JSON.stringify({stories:stories.length,lines,hits,carets,missing:[...missing]}));
