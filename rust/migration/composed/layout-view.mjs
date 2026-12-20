// Keep source, logical lines and actual page geometry in every host trace.
export function projectLayout(p,d){
  const blocks=new Map(d.blocks.map(b=>[b.id,b]));
  const lines=b=>b?.lines.map(l=>[l.text,l.sourceStart,l.sourceEnd,l.bbox,l.baseline,!!l.hyphenated])??[];
  const items=parts=>parts.filter(o=>o.kind==='frame').map(o=>o.frame.id);
  const pages=d.pages.map(page=>{
    const {index,width,height,contentArea,pageLabel,composed:c}=page;
    const sheet={index,width,height,contentArea,pageLabel};
    if(!c)return sheet;
    const painted=p.composedPaintOrder(page);
    const frames=c.frames.map(f=>{
      const {id,name,rect,rotate,layer,scale,overflowPx,styleId,configPath,sourceStart,sourceEnd,continuedFrom,continuesTo}=f;
      const content=f.blockIds.map(key=>{
        const b=blocks.get(key);
        return {id:key,type:b?.type,box:b?.bbox,start:b?.sourceStart,end:b?.sourceEnd,lines:lines(b)};
      });
      const hit=p.sourceAt(d,index,rect.x+rect.width/2,rect.y+rect.height/2);
      return {id,name,rect,rotate,layer,scale,overflowPx,styleId,configPath,sourceStart,sourceEnd,continuedFrom,continuesTo,
        content,center:hit.map(r=>[r.level,r.id,r.source])};
    });
    const {template,fenceIndex,role,attrs,attrSources,configPath,sourceStart,sourceEnd,log}=c;
    return {...sheet,template,fenceIndex,role,attrs,attrSources,configPath,sourceStart,sourceEnd,log,
      frames,paint:items(painted),read:items(p.composedReadingOrder(painted))};
  });
  return {pages,config:d.configWarnings??[],warnings:d.contentWarnings??[]};
}
