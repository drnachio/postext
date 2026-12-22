// Compare ordinary flow in books that also contain composed sheets.
// The unchanged 1.x input is checked before deriving any additional cases.
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {p,missing,hash,openings} from './faces.mjs';
import {capture,p as recorded} from '../comics/capture.mjs';
assert.equal(recorded,p,'use --modules with the compiled original 1.x sources');

export function sample(row,at,insert){
  const {key,config,resources,markdown}=row;
  const start=Buffer.byteLength(markdown.slice(0,at));
  assert(at>=0&&at<=markdown.length,key);
  return {key,config,resources,markdown,at,inspectMixed:{start,insert}};
}
function* mixed(){
  const raw=readFileSync(join(process.argv[3],'inputs.ndjson'));
  const pin=readFileSync(new URL('../baseline/composed/traces.sha256',import.meta.url),'utf8');
  assert.equal(hash(raw),pin.split('\n').find(row=>row.endsWith(' inputs.ndjson')).split(' ')[0]);
  const rows=raw.toString().split('\n').filter(Boolean).map(s=>JSON.parse(s));
  assert.equal(rows.length,61);
  let cases=0,extra=0;
  for(const row of rows){
    const {key,markdown}=row;
    const guide=key.endsWith('/postext-guide.postext#10');
    const spread=/\/(illustrated-timeline-spread|magazine-threaded-frames)\.postext#0$/.test(key);
    if(!guide&&!spread&&!['neighbors','spread','unknown','no-flow','cycle'].includes(key))continue;
    const at=guide?markdown.indexOf('In the previous chapters'):key==='neighbors'?markdown.indexOf('After.'):markdown.length;
    const edit=guide?'In the opening pages we followed a single column. ':key==='neighbors'?'A second note. ':'\n\nAfter the frames, ordinary text resumes here.';
    yield sample(row,at,edit);
    cases++;
    if(spread){
      const tail='\n\nA small note after the last page.\n\nThe reader turns back to the map and its key.';
      const extraRow={...row,key:'tail/'+key,markdown:markdown+tail};
      yield sample(extraRow,markdown.length+tail.indexOf('The reader'),'An earlier edition put this note first. ');
      extra++;
    }
  }
  assert.equal(cases,13);
  assert.equal(extra,6);
}
const rect=({x,y,width,height})=>{
  assert([x,y,width,height].every(Number.isFinite),'nonfinite frame');
  return {x,y,width,height};
};
const span=b=>b.sourceStart==null?null:[b.sourceStart,b.sourceEnd];
const line=l=>({text:l.text,source:span(l),frame:rect(l.bbox),baseline:l.baseline,hyphen:!!l.hyphenated});
function project(doc){
  const pages=[],columns=[],heads=[],body=[],slots=[];
  for(const p of doc.pages){
    const page=p.index;
    pages.push([page,p.pageLabel,!!p.composed]);
    if(p.composed)continue;
    for(const c of p.columns){
      const column=c.index;
      columns.push([page,column,rect(c.bbox),c.bbox.height-c.availableHeight]);
      for(const b of c.blocks){
        if(b.type==='heading'){
          heads.push({page,column,level:b.headingLevel,hidden:!!b.hidden,
            source:span(b),frame:rect(b.bbox),lines:b.lines.map(line)});
        }else if(!b.hidden&&(b.type==='paragraph'||b.type==='listItem')){
          for(const l of b.lines)body.push([page,column,b.type,line(l)]);
        }
      }
    }
  }
  for(const {page,column,owner,level,style,advanced,slot,block}of openings(doc)){
    if(doc.pages[page].composed)continue;
    const marks=slot.blocks.map(b=>({
      kind:b.kind,id:b.elementId,frame:rect(b.bbox),source:span(b),
      ...(b.kind==='image'?{file:b.fileId,alt:b.altText??null,crop:b.crop??null}:{}),
      ...(b.href?{href:b.href}:{}),
      ink:b.color??b.box?.backgroundColor??null,
      lines:(b.lines??[]).map(l=>[l.text,l.xOffset,l.baselineY,l.width])
    }));
    slots.push({page,column,level,style:style??null,owner,advanced,
      source:span(block),frame:rect(slot.bbox),marks});
  }
  const warnings=(doc.warnings??[]).map(w=>w.code??String(w));
  return {pages,columns,heads,body,slots,warnings};
}
const input=process.argv.includes('--recover')?(await import('./recover.mjs')).recoveries(sample):
  process.argv.includes('--design')?(await import('./cases.mjs')).designs(sample):mixed();
capture('mixed',input,(_,row,time)=>{
  missing.clear();
  const {markdown,resources,config,at,inspectMixed:{start,insert},key}=row;
  assert.equal(Buffer.byteLength(markdown.slice(0,at)),start);
  const edited=markdown.slice(0,at)+insert+markdown.slice(at);
  const check=(name,text)=>{
    const build=()=>p.buildDocument({markdown:text,resources},config);
    const doc=build();
    const expected=project(doc);
    if(!doc.converged)console.warn('unsettled',name,key);
    assert.deepEqual(project(time(name,build)),expected,key);
    assert.deepEqual([...missing],[],key);
    return expected;
  };
  return [check('compose',markdown),check('changed',edited)];
});
