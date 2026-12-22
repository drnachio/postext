// Observe the winning support points in two 1.x cases. A second,
// isolated run can test the effect of just the independently verified
// operations. No production module or pinned transcript is written.
import {strict as assert} from 'node:assert';
import {registerHooks} from 'node:module';
import {pathToFileURL} from 'node:url';
import {join} from 'node:path';
import {readFileSync,realpathSync,writeFileSync} from 'node:fs';

const root=process.env.POSTEXT_LETTER_DIST;
const file=pathToFileURL(realpathSync(join(root,'comics/lettering/shapes.js'))).href;
const override=process.argv[4]!=='--illustrated'?JSON.parse(readFileSync(process.argv[4],'utf8')):null;
const signature='return { a: best.a, b: best.b };';
let seen=0;
const hook=registerHooks({load(url,ctx,next){
  const r=next(url,ctx);
  if(url!==file)return r;
  let src=Buffer.from(r.source).toString();
  if(override){
    const from=src.indexOf('export function fitSuperellipse('), to=src.indexOf(signature);
    assert(from>=0&&to>from);
    const original=src.slice(from,to);
    assert.equal(original.split('Math.pow(').length,4);
    src=src.slice(0,from)+original.replaceAll('Math.pow(','checkedPower(')+src.slice(to)
      +'\nconst operations='+JSON.stringify(override)+';'
      +'function checkedPower(x,y){for(const p of operations){if(p.x===x&&p.y===y)return p.rounded;}return Math.pow(x,y)}';
  }
  assert.equal(src.split(signature).length,2);
  seen++;
  return {...r,source:src.replace(signature,'tap?.(points,c,n,best,b0);'+signature)
    +'\nlet tap;export function observe(fn){tap=fn};'};
}});
const {read,missing}=await import('./faces.mjs');
const {letterPanelDetailed}=await read('comics/lettering/letter');
const {observe}=await read('comics/lettering/shapes');
hook.deregister();
assert.equal(seen,1);
const rows=readFileSync(join(process.argv[3],process.env.POSTEXT_ENGINE,'illustrated-results.jsonl'),'utf8').trimEnd().split('\n').map(s=>JSON.parse(s));
const proofs=[],observed=[];
for(const [key,itemId] of [['one-page-six-languages/content.zh.md/0/0','1:0'],['tebeo-album-page/content.es.md/0/0','6:1']]){
  const {control}=rows.find(r=>r.key===key);
  const {panel,items,env}=control.requests.find(c=>c.items.some(i=>i.id===itemId));
  const box=control.pages.flatMap(p=>p.comic.balloons).find(b=>b.id===itemId).bbox;
  observe((points,c,n,best,b0)=>{
    if(Math.abs(best.a*2-box.width)>1e-6||Math.abs(best.b*2-box.height)>1e-6)return;
    const i=Array.from({length:91},(_,i)=>i).find(i=>b0*Math.pow(4,i/90)===best.b);
    const candidates=points.flatMap(p=>{
      const dx=Math.abs(p.x-c.x),qy=Math.abs(p.y-c.y)/best.b;
      const powered=Math.pow(qy,n),t=1-powered,denominator=Math.pow(t,1/n);
      if(dx/denominator!==best.a)return [];
      return [{dx,qy,powered,denominator}];
    });
    proofs.push({key,itemId,box,c,n,best,b0,i,candidates});
  });
  const result=letterPanelDetailed(panel,items,env);
  const chosen=result.balloons.find(b=>b.id===itemId);
  observed.push({key,itemId,box:chosen.bbox,tip:chosen.tailTip});
  if(!override)assert.deepEqual(chosen.bbox,box);
}
assert.deepEqual([...missing],[]);
assert.equal(proofs.length,2);
writeFileSync(join(process.argv[2],'fit.json'),JSON.stringify({proofs,observed}),{flag:'wx'});
console.log(process.env.POSTEXT_ENGINE,'winning support points',proofs.length);
