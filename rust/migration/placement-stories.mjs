// Deliberately separate geometry in the page frame from geometry local
// to the resource. Never infer the actual rotation from the request.
import {cellStories} from './word-tables.mjs';
const cases=[];
for (const kind of ['note','figure-note']){
  const story=cellStories.find(v=>v.id==='tbl-'+kind);
  for(const [layout,settings] of [
    ['body',{}],
    ['columns',{layoutType:'double'}],
    ['vertical',{writingMode:'vertical-rl'}],
  ]){
    for(const position of ['here','auto','top','bottom']){
      for(const rotate of [undefined,'cw','ccw']){
        if(rotate&&position==='bottom')continue;
        const id=[kind,layout,position,rotate??'up'].join('-');
        const placement={position,rotate};
        cases.push({...story,id,resources:story.resources.map(r=>({...r,placement:{...r.placement,...placement}})),
          config:{layout:{layoutType:'single',...settings}},
          chapters:story.chapters.map(c=>({...c,markdown:'Start.\n\n'+c.markdown+'\n\nEnd.'}))});
      }
    }
  }
  for(const width of [.4,{unit:'mm',value:36},1]){
    for (const align of ['left','center','right','start','end']){
      for(const position of ['here','top']){
        const id=[kind,position,align,typeof width==='number'?width:'mm'].join('-');
        cases.push({...story,id,resources:story.resources.map(r=>({...r,placement:{...r.placement,position,width,align}}))});
      }
    }
  }
}
export const placements=cases;
