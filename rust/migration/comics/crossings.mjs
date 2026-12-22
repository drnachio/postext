// Pair routing in isolation. The first example is polish.test.ts's
// original crossed pair. Keep placements separate from requested units.
import {strict as assert} from 'node:assert';
import {join} from 'node:path';
import {pathToFileURL} from 'node:url';
import {capture} from './capture.mjs';

const read=name=>import(pathToFileURL(join(process.env.POSTEXT_LETTER_DIST,
  'comics/lettering',name+'.js')));
const {buildBody}=await read('shapes');
const {presetLetteringStyles}=await read('presets');
const {uncrossTails}=await read('placement/search');
const em=12;
const style=presetLetteringStyles({fontSizePx:em,locale:'en',fontFamily:'Test'}).speech;

function unit(id,order,w,h,x,y){
  const body=buildBody([{x:-w/2+6,y:-h/2+6,width:w-12,height:h-12}],em,style,id);
  const v={bodies:[body],reshaped:false,bbox:body.bbox,samples:[...body.core,body.centre],rim:body.hull};
  return {id,order,kind:'balloon',variants:[v],target:{kind:'point',point:{x,y}},
    sourceStart:0,sourceEnd:1,em};
}

const controls=[];
for(const direction of ['ltr','rtl']){
  for(const name of ['pair','correct','locked','caption','same','wide','trio','four','reversed']){
    const panel={index:0,polygon:[{x:0,y:0},{x:600,y:0},{x:600,y:360},{x:0,y:360}],
      bbox:{x:0,y:0,width:600,height:360},insetPx:6,direction,writingMode:'horizontal',
      locale:'en',anchors:[],dpi:96};
    const units=[unit('a',0,name==='wide'?215:120,60,480,300),
      unit('b',1,120,name==='wide'?90:60,name==='same'?480:120,300)];
    if(name==='locked')units[0].pin={x:120,y:120};
    if(name==='caption')units[1].kind='caption';
    if(['trio','four'].includes(name))units.push(unit('c',2,96,44,352,320));
    if(name==='four')units.push(unit('d',3,104,48,202,344));
    const xs=name==='correct'?[480,120]:[120,480,246,376];
    const crossed=units.map((u,i)=>({id:u.id,variant:0,at:{x:xs[i],y:i<2?120:48}}));
    if(name==='reversed')crossed.reverse();
    controls.push({key:direction+'/'+name,panel,units,identityOfTarget:units.map(()=>null),crossed});
  }
}
function project(layout){
  return layout.map(({unit,variant,at})=>({id:unit.id,variant,at}));
}
capture('crossings',controls,(_,row,time)=>{
  const input=row.crossed.map(({id,...pose})=>({...pose,unit:row.units.find(u=>u.id===id)}));
  const settled=time('uncross',()=>uncrossTails(row.panel,input));
  assert.deepEqual(project(input),row.crossed);
  if(row.key==='ltr/pair'){
    assert(settled[0].at.x>settled[1].at.x);
    assert.deepEqual(uncrossTails(row.panel,settled),settled);
  }
  return project(settled);
});
