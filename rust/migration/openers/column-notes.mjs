// Read note floats independently of ordinary column rows. The
// citing paragraph is identified by its actual inline segments.
import assert from 'node:assert/strict';
import {callouts as columns, placed as body} from './columns.mjs';

const lane=(text,attrs='count=2')=>':::columns{'+attrs+'}\n'+text+'\n:::';
const box=text=>':::callout{type="card"}\n'+text+'\n:::';
const rows=n=>Array.from({length:n},(_,i)=>'Shore '+(i+1)+' coast.').join('\n\n');
const one='Shore[^n].', two='Road[^m].', both=one+'\n\n'+two;
const head='Marée.\n\n', tail='\n\nAfter.';
const listed=lane(one+'\n\n'+rows(6));
const pairs=lane(both+'\n\n'+rows(4));
const end='\n\n[^n]: At the coast.', other='\n\n[^m]: Next to the road.';
const spread={spread:true,height:180};
const examples=[
  ['note',listed],['terminal',listed,{terminal:true}],['prose',one+'\n\n'+rows(6)],
  ['same',lane('Water[^n], land[^m].\n\n'+rows(4))],['two',pairs],
  ['first',one+'\n\n'+listed],['twice',listed+'\n\n'+one],
  ['box',box(one)],['boxedPair',box(both)],['inside',box(pairs)],
  ['innerBox',lane(box(one)+'\n\n'+rows(4))],['terminalBox',box(both),{terminal:true}],
  ['streams',lane(both+'\n\n'+rows(6),'count=2 breaks=2')],
  ['twoGroups',listed+'\n\n'+lane(two+'\n\n'+rows(3))],
  ['second',rows(9)+'\n\n'+listed,{height:180,double:true}],
  ['long',lane(rows(14)+'\n\n'+both+'\n\n'+rows(12)),{height:191}],
  ['page',lane(both+'\n\n'+rows(4),'count=2 span=page'),{double:true}],
  ['mixed',listed+'\n\n'+two],['post',box(one)+'\n\n'+two],
  ['deferred',rows(10)+'\n\n'+both+'\n\n'+rows(15),spread],
  ['deferredBox',rows(10)+'\n\n'+box(both)+'\n\n'+rows(15),spread],
  ['deferredGroup',rows(10)+'\n\n'+pairs+'\n\n'+rows(15),spread],
  ['spreadEnd',rows(10)+'\n\n'+both,{...spread,terminal:true}],
  ['spreadTerminal',rows(10)+'\n\n'+pairs,{...spread,terminal:true}],
];

export function* callouts(sample){
  const templates=[...columns(sample)];
  assert.equal(examples.length,24);
  // Horizontal documents fall back to column placement for spread.
  // Keep them as distinct controls alongside actual vertical spreads.
  const horizontal=examples.filter(([, , opt])=>opt?.spread).map(([n,t,o])=>['horizontal-'+n,t,{...o,fallback:true}]);
  for(const [name,text,opt={}] of [...examples,...horizontal])for(const mode of ['flow','legacy']){
    const base=templates.find(r=>r.key==='columns/'+mode+'/'+(text.includes(':::callout')?'nested-box':'note'));
    const config=structuredClone(base.config);
    if(opt.double){config.layout.layoutType='double';config.page.width.value=540;}
    if(opt.height)config.page.height.value=opt.height;
    if(opt.spread){
      config.footnotes={placement:'spread'};
      if(!opt.fallback){
        config.layout.writingMode='vertical-rl';
        [config.page.width,config.page.height]=[config.page.height,config.page.width];
      }
    }
    const markdown=head+text+(opt.terminal?'':tail)+end+(text.includes('[^m]')?other:'');
    const key='notes/'+mode+'/'+name;
    const at=markdown.indexOf(text.includes('Water')?'Water':one);
    assert(at>=0);
    const row=sample({key,markdown,resources:[],config},at,'New context.\n\n');
    row.inspectNotes=true;
    if(name==='note'){
      assert.equal(markdown,base.markdown);
      assert.deepEqual(row.inspectMixed.start,base.inspectMixed.start);
    }
    yield row;
  }
}

export function placed(doc){
  const state=body(doc);
  const notes=[],areas=[],citers={};
  for(const b of doc.blocks){
    if(b.hidden)continue;
    for(const l of b.lines)for(const s of l.segments??[]){
      if(s.footnoteId!==undefined)citers[s.footnoteId]??=b.contentIndex;
    }
  }
  for(const page of doc.pages){
    for(const a of page.footnoteAreas??[]){
      areas.push([page.index,a.columnIndex,a.bbox,a.noteIds]);
    }
    for(const b of page.floats??[]){
      if(b.footnoteNote===undefined)continue;
      const lines=b.lines.map(l=>({text:l.text,source:[l.sourceStart,l.sourceEnd],baseline:l.baseline,frame:l.bbox}));
      notes.push({id:b.footnoteNote,index:b.contentIndex,page:page.index,column:b.columnIndex,frame:b.bbox,lines});
    }
  }
  assert.equal(notes.length,doc.blocks.filter(b=>b.footnoteNote!==undefined).length);
  return {...state,citers,areas,notes};
}
