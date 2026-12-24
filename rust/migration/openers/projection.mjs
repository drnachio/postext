// Preserve the original page, occupied column height and authored line coordinates.
import {strict as assert} from 'node:assert';
import {openings} from './faces.mjs';

const rect=({x,y,width,height})=>{
  assert([x,y,width,height].every(Number.isFinite),'nonfinite frame');
  return {x,y,width,height};
};
const span=b=>b.sourceStart==null?null:[b.sourceStart,b.sourceEnd];
const line=l=>({text:l.text,source:span(l),frame:rect(l.bbox),baseline:l.baseline,hyphen:!!l.hyphenated});
export function project(doc){
  const pages=[],columns=[],heads=[],body=[],slots=[],beside=[];
  for(const p of doc.pages){
    const page=p.index;
    pages.push([page,p.pageLabel,!!p.composed]);
    if(p.composed)continue;
    for(const c of p.columns){
      const column=c.index;
      columns.push([page,column,rect(c.bbox),c.bbox.height-c.availableHeight]);
      for(const b of c.blocks){
        if(b.type==='heading'){
          heads.push({page,column,level:b.headingLevel,hidden:!!b.hidden,
            source:span(b),frame:rect(b.bbox),lines:b.lines.map(line)});
        }else if(!b.hidden&&(b.type==='paragraph'||b.type==='listItem')){
          for(const l of b.lines)body.push([page,column,b.type,line(l)]);
        }
      }
    }
    // Text of the boxes that stand outside the flow, such as those of a
    // side column.
    for(const b of p.floats??[]){
      if(b.hidden||b.containerId==null||b.footnoteNote)continue;
      if(b.type==='heading'||b.type==='paragraph'||b.type==='listItem'){
        for(const l of b.lines)beside.push([page,b.type,line(l)]);
      }
    }
  }
  for(const {page,column,owner,level,style,advanced,slot,block}of openings(doc)){
    if(doc.pages[page].composed)continue;
    const marks=slot.blocks.map(b=>({
      kind:b.kind,id:b.elementId,frame:rect(b.bbox),source:span(b),
      ...(b.kind==='image'?{file:b.fileId,alt:b.altText??null,crop:b.crop??null}:{}),
      ...(b.href?{href:b.href}:{}),
      ink:b.color??b.box?.backgroundColor??null,
      lines:(b.lines??[]).map(l=>[l.text,l.xOffset,l.baselineY,l.width])
    }));
    slots.push({page,column,level,style:style??null,owner,advanced,
      source:span(block),frame:rect(slot.bbox),marks});
  }
  const warnings=(doc.warnings??[]).map(w=>w.code??String(w));
  return {pages,columns,heads,body,slots,...(beside.length?{beside}:{}),warnings};
}
