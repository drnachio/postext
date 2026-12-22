// The unmodified 1.x VDT remains the source of plate geometry.
import {units} from './reflow-inputs.mjs';

const rect=({x,y,width,height})=>[x,y,width,height].map(units);

export function plateProjection(doc,vdt){
  const sheets=[],pictures=[];
  for(const page of doc.pages){
    const running=(page.header?.blocks??[]).filter(b=>b.kind==='text').flatMap(b=>b.lines.map(l=>l.text));
    sheets.push([page.role,page.pageLabel,rect(vdt.flowRectToPage(page,page.contentArea)),running,page.edgePlate??null]);
    const inspect=(f,floating)=>{
      const rb=f.resourceBlock;
      if(!rb)return;
      const {x,y}=f.bbox;
      const {resource,bodyRect:body,bodySource:crop,captionBar:bar}=rb;
      // Resource text and bars use absolute sheet coordinates, except
      // inside a turned frame. Picture offsets are relative to the block.
      const sheet=r=>vdt.flowRectToPage(page,vdt.resourceBlockRectToPage(rb,r));
      const origin=rb.rotation?{x:0,y:0}:{x,y};
      const placed={...body,x:body.x+origin.x,y:body.y+origin.y};
      const lines=[];
      for(const field of ['caption','note'])for(const line of rb[field+'Lines']??[]){
        const start=vdt.resourceBlockToPage(rb,line.bbox.x,line.baseline);
        const baseline=vdt.flowToPage(page,start.x,start.y).y;
        lines.push([field,line.text,rect(sheet(line.bbox)),units(baseline)]);
      }
      const bitmap=resource.bitmap;
      const ppi=bitmap?[units(bitmap.width*(crop?.width??1)*doc.config.page.dpi/body.width),
        units(bitmap.height*(crop?.height??1)*doc.config.page.dpi/body.height)]:null;
      pictures.push({page:page.index,id:resource.id,float:floating,frame:rect(vdt.flowRectToPage(page,f.bbox)),
        body:rect(sheet(placed)),crop:crop?rect(crop):null,lines,
        bar:bar?[rect(sheet(bar.rect)),bar.background.toLowerCase()]:null,
        scale:rb.plateScale===undefined?null:units(rb.plateScale),ppi,alt:resource.altText??''});
    };
    for(const f of page.floats??[])inspect(f,true);
    for(const column of page.columns)for(const f of column.blocks)inspect(f,false);
  }
  return {sheets,pictures};
}
