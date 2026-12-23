// Compare each stream when two or more splittable groups end a page.
// Keep hard boundaries and a disabled-balancing twin for every source.
import assert from 'node:assert/strict';
import {callouts as regular} from './closing-insets.mjs';
export {placed} from './closing-insets.mjs';

const rows=(n,label='Bay')=>Array.from({length:n},(_,i)=>label+' '+(i+1)+'.').join('\n\n');
const fence=(open,text)=>open+'\n'+text+'\n:::';
const group=(n,attrs='',label)=>fence(':::columns{count=2'+attrs+'}',rows(n,label));
const box=n=>fence(':::callout{type="card"}',rows(n));
const join=(...items)=>items.join('\n\n');
const examples=[
  ['lead',join('Foreword.',group(5))],
  ['prose',join(rows(5,'Foreword'),group(7))],
  ['two',join(group(3),group(4,'','Road'))],
  ['stack',join(rows(2,'Foreword'),group(3),group(6,'','Road'))],
  ['independent',group(10,' breaks=4')],
  ['margin',group(4,' marginBottom=13pt')],
  ['box',box(3)],
  ['short',group(1)],['long',group(19)],['continued',group(25)],
  ['triple',group(9)],['vertical',group(7)],
  ['newPage',join(group(4),':::pagebreak',group(3,'','Road'))],
  ['newColumn',join(group(4),':::columnbreak',group(3,'','Road'))],
  ['cited',join('Foreword[^m].',group(5))],
  ['kept',join(rows(3,'Foreword'),'## Crossing',group(4))],
];

export function* callouts(sample){
  const templates=[...regular(sample)];
  const card=templates.find(r=>r.key==='tailbands/open/0/box').config.calloutStyles;
  let count=0;
  for(const [name,text] of examples)for(const mode of ['balanced','open']){
    for(const kind of ['pair','eight','parallel','cut']){
      const base=templates.find(r=>r.key==='tailbands/'+mode+'/0/'+kind);
      const config=structuredClone(base.config);
      if(name==='box')config.calloutStyles=structuredClone(card);
      if(name==='triple')Object.assign(config.layout,{layoutType:'multiple',columnCount:3});
      if(name==='vertical'){
        config.layout.writingMode='vertical-rl';
        [config.page.width,config.page.height]=[config.page.height,config.page.width];
      }
      const markdown=join(text,base.markdown)+(name==='cited'?'\n\n[^m]: Next.':'');
      const key='tailbands/'+mode+'/'+name+'/'+kind;
      const row=sample({key,markdown,resources:[],config},text.length+2+base.at,base.inspectMixed.insert);
      row.inspectTailbands=true;
      count++;yield row;
    }
  }
  assert.equal(count,128);
}
