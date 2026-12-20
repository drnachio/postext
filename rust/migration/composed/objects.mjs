// Measure inner resource geometry independently of a frame's placeholder
// line. Capture cells even when empty, including merged cells.
import { appendFileSync } from 'node:fs';

export function geometry(p, page, frame, block) {
  const r = block.resourceBlock;
  const inner = b => r.rotation ? b : {...b,x:b.x+block.bbox.x,y:b.y+block.bbox.y};
  const pageBox = b => p.flowRectToPage(page,p.resourceBlockRectToPage(r,b));
  const box = b => [b.x,b.y,b.width,b.height];
  const body = box(pageBox(inner(r.bodyRect)));
  const fields = [];
  function lines(name,rows) {
    for (const l of rows??[]) {
      const o = p.resourceBlockToPage(r,l.bbox.x,l.baseline);
      const base = p.flowToPage(page,o.x,o.y);
      fields.push({name,text:l.text,box:box(pageBox(l.bbox)),baseline:[base.x,base.y]});
    }
  }
  lines('caption',r.captionLines);
  lines('note',r.noteLines);
  // The placement pass has already shifted the cells and their lines.
  const cells = (r.table?.cells??[]).map(c=>{
    lines('cell:'+c.row+':'+c.col,c.lines);
    return {row:c.row,col:c.col,rows:c.rowSpan,cols:c.colSpan,header:c.isHeader,box:box(pageBox(c.rect))};
  });
  return {page:page.index,frame:frame.id,id:r.resource.id,body,cells,fields};
}

export function run(p,src,assets) {
  let total=0,placed=0,cells=0,fields=0;
  for (const row of src.toString().split('\n')) {
    if (!row) continue;
    const {key,config,markdown,resources} = JSON.parse(row);
    const doc=p.buildDocument({markdown,resources},config);
    const blocks=new Map(doc.blocks.map(b=>[b.id,b]));
    const items=[];
    for (const page of doc.pages) for (const f of page.composed?.frames??[]) {
      for (const id of f.blockIds) {
        const block=blocks.get(id);
        if (!block?.resourceBlock) continue;
        const item=geometry(p,page,f,block);
        items.push(item);
        cells+=item.cells.length;
        fields+=item.fields.length;
      }
    }
    total++;
    placed+=items.length;
    appendFileSync(assets('expected.ndjson'),JSON.stringify({key,items})+'\n');
  }
  console.log(p.activeEngineKind(),{total,placed,cells,fields});
}
