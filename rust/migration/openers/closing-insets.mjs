// A trailing box is an item in the body band and can also break
// inside its own content. Exercise both decisions on the same page.
import assert from 'node:assert/strict';
import {callouts as columns} from './columns.mjs';
import {placed as notes} from './column-notes.mjs';
import {project} from './projection.mjs';

export function placed(doc){
  return {...notes(doc),columns:project(doc).columns};
}

const join=xs=>xs.filter(Boolean).join('\n\n');
const rows=(n,label='Shore')=>join(Array.from({length:n},(_,i)=>label+' '+(i+1)+'.'));
const calls='Shore[^n].\n\nRoad[^m].';
const definitions=long=>'\n\n[^n]: '+(long?'Shore. '.repeat(300).trimEnd():'By the sea.')+'\n\n[^m]: Next.';
const variants=[
  ['one',1],['pair',2],['odd',3],['four',4],['six',6],['eight',8],
  ['many',14],['cut',26],['pages',54],
  ['parallel',10,{attrs:' breaks=4'}],['three',8,{count:3}],
  ['top',4,{attrs:' marginTop=13pt'}],['bottom',6,{attrs:' marginBottom=13pt'}],
  ['box',4,{box:true}],['small',2,{notes:'small'}],['long',2,{notes:'long'}],
];

export function* callouts(sample){
  const templates=[...columns(sample)];
  const base=templates.find(r=>r.key==='columns/flow/inside');
  let count=0;
  for(const [name,n,opt={}] of variants)for(const head of [0,1,3,7])for(const balance of [true,false]){
    const config=structuredClone(base.config);
    const {box,attrs='',notes,count:lanes=2}=opt;
    config.layout.layoutType='double';
    config.page.width.value=540;
    config.page.height.value=191;
    if(balance)delete config.headings.balancing;
    if(!box)delete config.calloutStyles;
    const body=notes?calls:rows(n);
    const open=box?':::callout{type="card"}':':::columns{count='+lanes+attrs+'}';
    const markdown=join([rows(head,'Foreword'),open+'\n'+body+'\n:::'])+(notes?definitions(notes==='long'):'');
    const key='tailbands/'+(balance?'balanced':'open')+'/'+head+'/'+name;
    const row=sample({key,markdown,resources:[],config},markdown.indexOf(body),'New context.\n\n');
    row.inspectTailbands=true;
    count++;yield row;
  }
  assert.equal(count,128);
}
