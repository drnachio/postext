// Vary the preceding run independently of the final inset. Retain the
// last-column measurements when an edit moves the closing page.
import assert from 'node:assert/strict';
import {callouts as regular} from './closing-insets.mjs';
export {placed} from './closing-insets.mjs';

const rows=n=>Array.from({length:n},(_,i)=>'Bay '+(i+1)+'.').join('\n\n');
const prose=n=>'The last light shone across the bay. '.repeat(n).trimEnd();
const group=text=>':::columns{count=2}\n'+text+'\n:::';
const heading='## The bay';
const examples=[
  ['text',prose(3)],['more',prose(11)],['split',prose(37)],
  ['two',prose(4)+'\n\n'+prose(5)],['ends',rows(9)+'\n\n'+prose(5)],
  ['carry',rows(26)],['space',rows(4)],['triple',rows(5)],
  ['vertical',rows(5)],['title',heading],['kept',rows(4)+'\n\n'+heading],
  ['numbered','1. Sail\n2. Rope\n3. Anchor\n4. Oar'],['previous',group(rows(5))],
  ['newPage',rows(5)+'\n\n:::pagebreak\n\n'+rows(3)],
  ['newColumn',rows(2)+'\n\n:::columnbreak\n\n'+rows(2)],
  ['cited','Road[^m].\n\n'+rows(2)],
];

export function* callouts(sample){
  const templates=[...regular(sample)];
  let count=0;
  for(const [name,text] of examples)for(const mode of ['balanced','open']){
    for(const kind of ['pair','eight','parallel','cut']){
      const base=templates.find(r=>r.key==='tailbands/'+mode+'/0/'+kind);
      const config=structuredClone(base.config);
      if(name==='space')config.bodyText.paragraphSpacing=true;
      if(name==='triple')Object.assign(config.layout,{layoutType:'multiple',columnCount:3});
      if(name==='vertical'){
        config.layout.writingMode='vertical-rl';
        [config.page.width,config.page.height]=[config.page.height,config.page.width];
      }
      const markdown=text+'\n\n'+base.markdown+(name==='cited'?'\n\n[^m]: Next.':'');
      const key='tailbands/'+mode+'/'+name+'/'+kind;
      const row=sample({key,markdown,resources:[],config},text.length+2+base.at,base.inspectMixed.insert);
      row.inspectTailbands=true;
      count++;yield row;
    }
  }
  assert.equal(count,128);
}
