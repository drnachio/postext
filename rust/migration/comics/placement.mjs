// Separate the stage that chooses origins from the stage that supplies
// possible line breaks, outlines, samples and joins. See observe-placement.
import {strict as assert} from 'node:assert';
import {collect,selection,replay,capture,letterPanelDetailed,lettered,sceneOf,candidates,
  positionAnchor,LEVELS,evaluate,missing} from './observe-placement.mjs';

const {requested,records,answers}=collect();
const anchors=['top-start','top','top-end','bottom-start','bottom','bottom-end'];
const verbose=!process.argv.includes('--smoke');
const choices=records.map(r=>JSON.parse(JSON.stringify(r)));
function compact(ev,terms){
  return {...ev,reasons:[...ev.reasons].sort(),terms};
}
const order=(a,b)=>a.order-b.order||(a.id<b.id?-1:a.id>b.id?1:0);
function losses(scene,units,placed){
  const first=[...units].sort(order).find(u=>!['sfx','note'].includes(u.kind))?.order??NaN;
  return units.map(unit=>{
    const others=placed.filter(p=>p.unit.id!==unit.id);
    const measure=(vi,at,level)=>{
      const terms={};
      const value=evaluate(scene,unit,vi,at,others,LEVELS[level],first,terms);
      return compact(value,terms);
    };
    const chosen=placed.find(p=>p.unit.id===unit.id);
    const samples=unit.variants.map((_,vi)=>{
      const list=candidates(scene,unit,vi);
      return [list[0],list[Math.floor(list.length/2)],list.at(-1)].map((at,i)=>measure(vi,at,i));
    });
    return {winner:measure(chosen.variant,chosen.at,chosen.level),samples};
  });
}
function origins(scene,units){
  return units.map(u=>{
    const item={...u};
    return item.variants.map((_,i)=>candidates(scene,item,i));
  });
}
if(!process.argv.includes('--solved')){
  capture('placement',choices,(_,row,time)=>{
    const {key,panel,units}=row;
    const scene=time('scene',()=>sceneOf(panel));
    const options=time('origins',()=>origins(scene,units));
    const edges=units.map(u=>u.variants.map(v=>anchors.flatMap(a=>[false,true].map(b=>positionAnchor(scene,v,a,b)))));
    const actual=replay(row);
    const pick=selection(actual);
    assert.deepEqual(pick,answers.get(key).chosen,key);
    const placed=actual.output.placed;
    // The target may be the exact head or mouth of the speaker.
    const linked=units.map(u=>placed.find(p=>p.unit.id===u.id).unit);
    const scoring=time('scores',()=>losses(scene,linked,placed));
    const {panel:_omit,...view}=scene;
    return {view,options,edges,pick,scoring};
  });
}
if(!process.argv.includes('--probes')){
  capture('solve',choices,(_,row,time)=>{
    const pick=selection(time('search',()=>replay(row)));
    assert.deepEqual(pick,answers.get(row.key).chosen,row.key);
    if(verbose)console.log('solve',row.key,pick.placed.length);
    return pick;
  });
  capture('lettered',requested,(_,row,time)=>{
    const {key,panel,items,env}=row;
    const call=()=>letterPanelDetailed(panel,items,env);
    const fresh=time('fresh',()=>{lettered.clear();return call()});
    const cached=time('cached',call);
    assert.deepEqual(cached,fresh,key);
    assert.deepEqual(fresh,answers.get(key).balloons,key);
    if(verbose)console.log('panel',key,fresh.balloons.length);
    return fresh;
  });
}
assert.deepEqual([...missing],[]);
