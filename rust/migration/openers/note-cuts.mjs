// An inset is laid out before pending calls are charged to the next
// body line. Compare cuts, note areas and true callers independently.
import assert from 'node:assert/strict';
import {callouts as notes} from './column-notes.mjs';
export {placed} from './column-notes.mjs';

const rows=n=>Array.from({length:n},(_,i)=>'Shore '+(i+1)+' coast.');
const both=['Shore[^n].','Road[^m].'];
const end=['[^n]: At the coast.','[^m]: Next to the road.'];
export function* callouts(sample){
  const templates=[...notes(sample)];
  const base=templates.find(r=>r.key==='notes/flow/long');
  const box=templates.find(r=>r.key==='notes/flow/boxedPair');
  const variants=[
    ['early',0,26],['cut',14,12],['edge',18,8],['across',19,7],['later',20,6],['last',26,0],
    ['short',2,2],['fits',6,6],['tight',8,8],['full',10,8],['another',4,42],
    ['apart',4,4,{split:18}],['direct',0,13,{direct:true}],
    ['terminal',14,12,{terminal:true}],['end',26,0,{terminal:true}],
    ['parallel',14,12,{parallel:true}],['parallelApart',0,6,{parallel:true,split:20}],
    ['inside',6,6,{box:true}],['boxed',2,4,{box:true}],['boxLong',6,20,{box:true}],
    ['groupInBox',14,12,{nested:true}],['tail',14,12,{extra:true}],
    ['secondCall',14,12,{repeat:true}],['after',26,0,{extra:true}],
  ];
  assert.equal(variants.length,24);
  for(const [name,n,m,opt={}] of variants)for(const height of [191,217])for(const layoutType of ['single','double']){
    const config=structuredClone(opt.box||opt.nested?box.config:base.config);
    config.page.height.value=height;
    if(layoutType==='double')config.page.width.value=540;
    config.layout.layoutType=layoutType;
    const lines=[...rows(n),both[0],...rows(opt.split??0),both[1],...rows(m)];
    let text=lines.join('\n\n');
    if(!opt.direct&&!opt.box)text=':::columns{count=2'+(opt.parallel?' breaks=15':'')+'}\n'+text+'\n:::';
    if(opt.nested||opt.box)text=':::callout{type="card"}\n'+text+'\n:::';
    const markdown=['Marée.',text,...(opt.terminal?[]:['After.']),...(opt.extra?rows(12):[]),
      ...(opt.repeat?[both[0]]:[]),...end].join('\n\n');
    const key='carry/'+layoutType+'/'+height+'/'+name;
    const row=sample({key,markdown,resources:[],config},markdown.indexOf(both[0]),'New context.\n\n');
    row.inspectCarry=true;
    row.inspectNotes=true;
    if(key==='carry/single/191/cut'){
      assert.equal(markdown,base.markdown);
      assert.deepEqual(config,base.config);
      assert.deepEqual(row.inspectMixed,base.inspectMixed);
    }
    yield row;
  }
}
