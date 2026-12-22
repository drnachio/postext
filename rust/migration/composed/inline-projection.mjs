// Centipixels for interoperability with the public 1.x VDT. Both
// hosts keep their native floating point values in the other tests.
const units=v=>Math.round(v*100);
const box=v=>v.map(units);
function components(line){
  const q=line.segments.find(r=>r.chip||r.swatch||r.href);
  if(q.href)return {href:q.href};
  if(q.chip){
    const c=q.chip;
    return {text:c.runs.map(r=>r.text).join(''),field:c.field.name,format:c.field.format,
      size:box([c.boxWidth,c.ascent,c.descent,c.paddingX,c.borderWidth,c.borderRadius])};
  }
  return {color:q.swatch.color,side:units(q.swatch.side),border:units(q.swatch.borderWidth)};
}
export function legacy(doc){
  const rows=[];
  for(const block of doc.blocks)for(const l of block.lines){
    const b=l.bbox;
    rows.push([block.pageIndex,l.text,l.sourceStart,l.sourceEnd,box([b.x,b.y,b.width,b.height,l.baseline]),components(l)]);
  }
  return rows;
}
export function retained(line,page){
  const href=line.runs.find(r=>r.href)?.href;
  const chip=line.runs.find(r=>r.chip)?.chip;
  const detail=chip?.kind==='swatch'?{
    color:'#'+(chip.background[3]===255?chip.background.slice(0,3):chip.background).map(n=>n.toString(16).padStart(2,'0')).join(''),
    side:units(chip.width),border:units(chip.borderWidth)
  }:chip?{
    text:chip.label?.text??'',field:chip.field,format:chip.attributes.format,
    size:box([chip.width,chip.ascent,chip.descent,chip.paddingX,chip.borderWidth,chip.borderRadius])
  }:{href};
  return [page,line.text,line.source.start.utf16,line.source.end.utf16,box([...line.bounds,line.baseline]),detail];
}
