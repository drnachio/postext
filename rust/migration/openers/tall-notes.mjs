// Oversized footnotes must stay in the printable part of the frame.
// Repeated words isolate line capacity. Numbered tokens test the order
// of fragments and make a dropped or repeated line visible in print.
import assert from 'node:assert/strict';
import {callouts as last} from './last-notes.mjs';
export {placed} from './column-notes.mjs';

const words=n=>Array.from({length:n},(_,i)=>'Cape'+String(i+1).padStart(3,'0')+'.').join(' ');
const examples=[
  ['control','full',10],['almost','full',150],['head','full',180],
  ['first','full',300],['alone','one',300],['last','full',1,300],
  ['both','full',300,300],['together','full',100,100],
  ['deep','full',800],['stack','nested',300],['cut','continued',300],
  ['same','two',300],['next','follows',300],['direct','prose',300],
  ['previous','prior',300],['numbered','full',300],
];
export function* callouts(sample){
  const templates=[...last(sample)];
  let count=0;
  for(const [name,base,n,m] of examples)for(const mode of ['single','double','vertical','spread']){
    const template=templates.find(r=>r.key==='last/'+mode+'/'+base);
    const config=structuredClone(template.config);
    const text=name==='numbered'?words(n):'Shore. '.repeat(n).trimEnd();
    let markdown=template.markdown.replace('At the coast.',text);
    if(m)markdown=markdown.replace('Next to the road.','Road. '.repeat(m).trimEnd());
    assert(markdown.includes(text));
    const key='tall/'+mode+'/'+name;
    const row=sample({key,markdown,resources:[],config},template.at,template.inspectMixed.insert);
    row.inspectTall=true;
    row.inspectNotes=true;
    count++;yield row;
  }
  assert.equal(count,64);
}
