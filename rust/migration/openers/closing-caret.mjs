// Isolate source boundaries, caret placement and selection of the last
// authored character. The display-list map remains independently visible.
import assert from 'node:assert/strict';
import {load,p,missing} from './faces.mjs';
import {callouts as marks} from './closing.mjs';
import {capture,p as recorded} from '../comics/capture.mjs';
const {lineSource}=await load('paint/displayList/source');
const {placeBodyLine}=await load('paint/displayList/lines');
const {caretAt,caretRect,rangeRects}=await load('geometry/index');
assert.equal(recorded,p);
await p.initMathEngine();
const {markdown:source,config}=marks(r=>r).next().value;
const rows=[
  ['stop','Inside.','.',140],
  ['owl','Inside🦉','🦉',143],
  ['letter','Inside𐐷','𐐷',143],
  ['quote','> Inside🦉','🦉',139],
  ['list','- Inside🦉','🦉',101],
  ['ordered','1. Inside🦉','🦉',106],
  ['strong','**Inside.**','.',91],
  ['link','[Inside.](https://a.com)','.',89],
  ['slant','Inside *day*','y',106],
  ['escape','Inside\\*','*',92],
  ['inline','Inside $a$','$a$',94],
  ['formula','Inside $x+1$','$x+1$',112],
  ['trailing','Inside🦉  ','🦉',92],
  ['combining','Inside é','é',95],
  ['joined','Inside👩‍🔬','👩‍🔬',98],
  ['preamble','Inside🦉','🦉',143,'---\ntitle: Harbour\n---\n\n'],
];
function* inputs(){
  for(const [name,body,final,width,front=''] of rows){
    for(const wrap of [true,false]){
      const settings=structuredClone(config);
      settings.page.width.value=wrap?width:400;
      const markdown=front+source.replace('Inside.',()=>body);
      const at=markdown.indexOf(body);
      const start=at+body.indexOf(final);
      const end=at+body.length;
      assert(start>=at&&at>=0);
      yield {key:name+'/'+(wrap?'wrapped':'wide'),markdown,config:settings,start,end,wrap};
    }
  }
}

capture('caret',inputs(),(_,row,time)=>{
  missing.clear();
  const {markdown,config,start,end,wrap,key}=row;
  const build=()=>p.buildDocument({markdown,resources:[]},config);
  const doc=time('compose',build);
  const b=doc.blocks.find(b=>b.statementEdges?.tail);
  assert(b,key);
  const l=b.lines.at(-1), body=wrap?b.lines.at(-2):l;
  assert.equal(l.text==='x',wrap,key);
  assert.equal(b.sourceEnd,end,key);
  const marker=placeBodyLine(l,b,false).line.runs.at(-1);
  assert.equal(marker.text,'x');
  const hits=[0.1,0.4,0.6,0.9].map(r=>[marker.x+r*marker.width,l.bbox.y+l.bbox.height/2]);
  const hit=time('hit',()=>caretAt(doc,0,...hits[0]));
  const offsets=hits.map(point=>caretAt(doc,0,...point)?.offset);
  assert.equal(hit?.offset,offsets[0]);
  const caret=time('caret',()=>caretRect(doc,end));
  const rects=time('selection',()=>rangeRects(doc,{start,end}));
  const last=body.bbox;
  assert(caret&&rects.length,key);
  assert.deepEqual([...missing],[],key);
  return {
    print:b.lines.map(l=>[l.text,l.bbox,l.baseline]),
    map:b.lines.map(l=>lineSource(b,l).map),
    boundary:[body.sourceEnd,l.sourceStart,l.sourceEnd],
    tail:b.sourceMap.slice(-b.statementEdges.tail),
    offsets,
    caret:[caret.from.x,caret.from.y],
    rects:rects.map(r=>r.rect),
    written:[last.y,wrap?last.x+last.width:placeBodyLine(body,b,false).line.runs.at(-3).x+
      placeBodyLine(body,b,false).line.runs.at(-3).width],
  };
});
