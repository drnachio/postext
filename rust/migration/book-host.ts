// Run the actual offline multi-chapter path including its font resolver.
import { strict as assert } from 'node:assert';
import { createRequire } from 'node:module';
import { resolve } from 'node:path';
import { Options } from '../../packages/postext-cli/src/args';
import { Reporter } from '../../packages/postext-cli/src/log';
import { openAndLayOut } from '../../packages/postext-cli/src/session';

process.env.DISABLE_SYSTEM_FONTS_LOAD = '1';
const require = createRequire(new URL('../../packages/postext-cli/package.json', import.meta.url));
const p = await import(require.resolve('postext'));
await import('../../packages/postext-cli/src/env');
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
const opts = new Options({offline:true,threads:1});
const reporter = new Reporter('quiet',true,true);
const {book,layout} = await openAndLayOut({command:'image',inputs:[resolve(process.argv[2]!)],opts,reporter});
const docs = layout.docs;
if(process.argv.includes('--raw')){
  console.log(JSON.stringify({version:p.POSTEXT_VERSION,book:book.name,resources:book.resources,config:book.config,docs,warnings:reporter.warnings}));
  process.exit(0);
}
const px=(n:number)=>Math.round(n*100);
const box=(r:{x:number;y:number;width:number;height:number})=>[px(r.x),px(r.y),px(r.width),px(r.height)];
const pages=[], columns=[], body=[], lines=[], objects=[], captions=[], cells=[], furniture=[];
for(const [chapter,d] of docs.entries()){
  const start=pages.length;
  for(const page of d.pages){
    const index=pages.length;
    pages.push([index,page.pageLabel,px(page.width),px(page.height),...box(page.contentArea)]);
    for(const col of page.columns) columns.push([index,col.index,...box(col.bbox),px(col.bbox.height-col.availableHeight)]);
    for(const part of [page.header,page.footer])for(const element of part?.blocks??[]){
      if(element.kind==='text')for(const line of element.lines)if(line.text)
        furniture.push([index,line.text,px(element.bbox.x+line.xOffset),px(line.baselineY),px(line.width)]);
      if(element.kind==='rule')furniture.push([index,'rule',...box(element.bbox)]);
    }
    for(const f of page.floats??[]){
      const r=f.resourceBlock!;
      const b=r.bodyRect;
      objects.push([index,f.columnIndex,r.resource.id,...box(f.bbox),...box({...b,x:f.bbox.x+b.x,y:f.bbox.y+b.y})]);
      for(const line of r.captionLines??[])captions.push([index,line.text,...box(line.bbox),px(line.baseline)]);
      for(const c of r.table?.cells??[])cells.push([index,c.row,c.col,c.rowSpan,c.colSpan,c.isHeader,...box(c.rect),
        c.lines.map(l=>[l.text,...box(l.bbox),px(l.baseline)])]);
    }
  }
  for(const f of d.blocks){
    const idx=[chapter,start+f.pageIndex,f.columnIndex,f.contentIndex];
    body.push([...idx,...box(f.bbox)]);
    for(const l of f.lines)lines.push([...idx,l.text,l.sourceStart,l.sourceEnd,...box(l.bbox),px(l.baseline),!!l.hyphenated]);
  }
}
console.log(JSON.stringify({file:process.argv[2],reference:{pages,columns,body,lines,objects,captions,cells,furniture},warnings:reporter.warnings.map(x=>x.kind)}));
