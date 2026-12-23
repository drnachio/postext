// A direct note can force a cut at its caller. The shorter prefix
// already delivered in the same column is an independent constraint.
import assert from 'node:assert/strict';
import {callouts as columns} from './columns.mjs';
export {placed} from './closing-insets.mjs';

const join=xs=>xs.filter(Boolean).join('\n\n');
const rows=(n,label)=>join(Array.from({length:n},(_,i)=>label+' '+(i+1)+'.'));
const call='Road[^n].',older='Gale[^m].';
const kinds=[
  ['early',1],['six',6],['seven',7],['eight',8],['nine',9],
  ['again',17],['third',26],['last',8,{last:true}],
  ['long',6,{words:18}],['late',8,{words:18}],
  ['previous',6,{previous:true}],['pair',7,{pair:true}],['next',6,{next:true}],
  ['line',7,{line:true}],['paragraph',6,{soft:true}],['repeated',8,{repeat:true}],
];
const styles=[
  ['one',1],['two',2],['three',3],
  ['turned',1,true],['turnedTwo',2,true],['turnedThree',3,true],
  ['balanced',2,false,true],['balancedThree',3,false,true],
];
export function* callouts(sample){
  const base=columns(sample).next().value;
  let count=0;
  for(const [layout,n,vertical,balance] of styles)for(const [name,head,opt={}] of kinds){
    const config=structuredClone(base.config);
    delete config.calloutStyles;
    if(balance)delete config.headings.balancing;
    config.layout.layoutType=['','single','double','multiple'][n];
    if(n===3)config.layout.columnCount=3;
    config.page.width.value=540;config.page.height.value=162;
    if(vertical){
      config.layout.writingMode='vertical-rl';
      [config.page.width,config.page.height]=[config.page.height,config.page.width];
    }
    const second=opt.previous||opt.pair||opt.next;
    const prefix=opt.previous?join([older,rows(head-1,'Bay')]):rows(head,'Bay');
    const text=opt.line?'A road.  \n'+call:opt.pair?'Road[^n] near the sea[^m].':
      opt.soft?'The last light shone across the bay. '.repeat(5)+call:call;
    const body=join([prefix,text,opt.next?older:'',opt.last?'':rows(12,'Hill'),opt.repeat?call:'']);
    const definition=opt.words?'Coast. '.repeat(opt.words).trimEnd():'At the coast.';
    const markdown=join([body,'[^n]: '+definition,second?'[^m]: An older note.':'']);
    const key='directnotes/'+layout+'/'+name;
    const row=sample({key,markdown,resources:[],config},0,'New context.\n\n');
    row.inspectTailbands=true;
    count++;yield row;
  }
  assert.equal(count,128);
}
