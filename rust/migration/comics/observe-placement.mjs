// Test-only observation of the repository's own compiled 1.x code.
// The synchronous loader targets one exact file, in memory. It never
// changes the checkout, installed package, or original distribution.
import {strict as assert} from 'node:assert';
import {registerHooks} from 'node:module';
import {pathToFileURL} from 'node:url';
import {join} from 'node:path';
import {readFileSync,realpathSync} from 'node:fs';
import {cases} from './placement-cases.mjs';

const file=pathToFileURL(realpathSync(join(process.env.POSTEXT_LETTER_DIST,'comics/lettering/letter.js'))).href;
const needle='const { placed, diagnostics } = placeUnits(panel, units, env.passes ?? 3, extend);';
const enter='export function letterPanelDetailed(panel, items, env = {}) {';
let seen=0;
const hooks=registerHooks({load(url,ctx,next){
  const res=next(url,ctx);
  if(url!==file)return res;
  const src=Buffer.from(res.source).toString();
  for(const s of [needle,enter])assert.equal(src.split(s).length,2,s);
  seen++;
  const source=src.replace(needle,'const {placed,diagnostics}=probe ? probe(placeUnits,panel,items,env,units,extend) : placeUnits(panel, units, env.passes ?? 3, extend);')
    .replace(enter,enter+'enter?.(panel,items,env);')
    +'\nlet probe,enter;export function observe(f,t){probe=f;enter=t};export {letterPanelFresh,pieceOf,lettered};';
  return {...res,source};
}});
const {p,capture}=await import('./capture.mjs');
const {missing,read,registerFaces}=await import('./faces.mjs');
const {plates,host}=await import('./art.mjs');
const {observe,letterPanelDetailed,letterPanelFresh,lettered}=await read('comics/lettering/letter');
const {layoutComicPage}=await read('comics/layoutPage');
hooks.deregister();
assert.equal(seen,1);
await registerFaces(JSON.parse(readFileSync(new URL('./panel-faces.json',import.meta.url))));
const {presetLetteringStyles}=await read('comics/lettering/presets');
const {placeUnits}=await read('comics/lettering/placement/search');
const {sceneOf}=await read('comics/lettering/placement/scene');
const {candidates,positionAnchor,LEVELS}=await read('comics/lettering/placement/candidates');
const {evaluate}=await read('comics/lettering/placement/cost');

export {capture,letterPanelDetailed,letterPanelFresh,lettered,placeUnits,sceneOf,candidates,positionAnchor,LEVELS,evaluate,missing};

const identity=(panel,unit)=>{
  if(unit.target.kind!=='point')return null;
  for(const [index,a] of panel.anchors.entries()){
    for(const k of ['mouth','head'])if(a[k]===unit.target.point)return [index,k];
  }
  return null;
};
function winner(result){
  return {placed:result.placed.map(({unit,variant,at,level})=>({id:unit.id,variant,at,level})),diagnostics:result.diagnostics};
}
export function collect(){
  const requested=[...cases(presetLetteringStyles)];
  if(!process.argv.includes('--controls')){
    for(const {key,text,settings,resources,views:[v]} of plates(p)){
      if(!key.startsWith('episode/'))continue;
      const ctx={resolved:host(p,settings,v),sourceOffset:v.sourceOffset,resources:new Map(resources.map(r=>[r.id,r])),page:{index:v.index},...v};
      let sheet=0;
      for(const b of p.parseMarkdown(text))if(b.comic){
        const before=requested.length;
        observe(null,(panel,items,env)=>{
          if(items.length)requested.push({key:[key,sheet,panel.index].join('/'),panel,items,env});
        });
        const page=layoutComicPage(b.comic,ctx);
        const entries=requested.slice(before);
        assert.equal(entries.flatMap(v=>v.items).length,page.balloons.length,key);
        sheet++;
      }
    }
  }
  assert.equal(new Set(requested.map(v=>v.key)).size,requested.length);
  const records=[],answers=new Map();
  observe(null,null);
  for(const row of requested){
    const {key,panel,items,env}=row;
    // Confirm the public result with and without observation.
    lettered.clear();
    const before=letterPanelDetailed(panel,items,env);
    let sample,chosen;
    observe((fn,area,local,opts,units,extend)=>{
      const main=units.map(u=>u.variants.length);
      const identityOfTarget=units.map(u=>identity(area,u));
      let extended=false;
      const result=fn(area,units,opts.passes??3,()=>{extended=true;return extend()});
      sample={key,panel:area,main,units,identityOfTarget,passes:opts.passes??3};
      chosen={...winner(result),extended};
      return result;
    });
    lettered.clear();
    const after=letterPanelDetailed(panel,items,env);
    observe(null,null);
    assert.deepEqual(before,after,key);
    assert(sample&&chosen,key);
    records.push(sample);
    answers.set(key,{chosen,balloons:before});
  }
  assert.deepEqual([...missing],[]);
  return {requested,records,answers};
}

// Rebuild object identity lost by portable exchange. An explicit point
// and a borrowed mouth at the same coordinates differ in the 1.x solver.
export function replay(row){
  const {panel,units,main,identityOfTarget,passes}=row;
  const choices=units.map((u,i)=>{
    const anchor=identityOfTarget[i];
    const target=anchor?{kind:'point',point:panel.anchors[anchor[0]][anchor[1]]}:u.target;
    if(anchor)assert.deepEqual(target,u.target);
    return {...u,target,variants:u.variants.slice(0,main[i])};
  });
  let extended=false;
  const output=placeUnits(panel,choices,passes,()=>{
    extended=true;
    let added=false;
    for(const [i,u]of choices.entries()){
      if(main[i]===units[i].variants.length)continue;
      u.variants.push(...units[i].variants.slice(main[i]));
      added=true;
    }
    return added;
  });
  return {output,extended};
}
export function selection({output,extended}){return {...winner(output),extended}}
