// Compare ordinary flow in books that also contain composed sheets.
// The unchanged 1.x input is checked before deriving any additional cases.
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {project} from './projection.mjs';
import {p,missing,hash,openings} from './faces.mjs';
import {capture,p as recorded} from '../comics/capture.mjs';
assert.equal(recorded,p,'use --modules with the compiled original 1.x sources');
if(process.argv.includes('--math')){
  await p.initMathEngine();
  assert(p.isMathReady(),'the math control needs a running engine');
}

// Author text and source offsets are independent controls. Include
// every code unit of non-BMP letters, and keep the CRLF/editor tests
// in the package separate from the complete-host comparison.
function verifyTitle(doc,text,key) {
  const end=text.indexOf(' {');
  assert(end>0&&text.startsWith('# ')&&key.startsWith('breaks/'),key);
  const [{block,slot}]=[...openings(doc)];
  const label=slot.blocks[0];
  assert.equal(block.sourceEnd,end,key);
  assert.equal(block.lines.at(-1).sourceEnd,end,key);
  // A field mirrors the letters, excluding closing style markers.
  assert.equal(label.sourceEnd,text.slice(0,end).replace(/\*+$/,'').length,key);
  const title=label.lines.map(l=>l.text).join(' ');
  const actual=[],expected=[];
  assert.equal(label.sourceMap.length,title.length,key);
  for(let i=0;i<title.length;i++) if(!/\s/.test(title[i])) actual.push([title[i],label.sourceMap[i]]);
  for(let i=2;i<end;i++) if(!/[\s\\*]/.test(text[i])) expected.push([text[i],i]);
  assert.deepEqual(actual,expected,key);
  assert.equal(title.replace(/\s+/g,' '),text.slice(2,end).replace(/\*/g,'').replace(/[\\\s]+/g,' '),key);
}

export function sample(row,at,insert){
  const {key,config,resources,markdown}=row;
  const start=Buffer.byteLength(markdown.slice(0,at));
  assert(at>=0&&at<=markdown.length,key);
  // The original column includes paragraphs inside an inset. Request
  // the full child projection from the outset for these controls.
  return {key,config,resources,markdown,at,inspectMixed:{start,insert},
    ...(key.startsWith('keepers/')||key.startsWith('panels/')||key.startsWith('space/')||key.startsWith('inside/')?{includeChildren:true}:{})};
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
const tabs=process.argv.includes('--closing-sequences')?await import('./closing-sequences.mjs'):
  process.argv.includes('--direct-notes')?await import('./direct-notes.mjs'):
  process.argv.includes('--column-turns')?await import('./column-turns.mjs'):
  process.argv.includes('--side-shares')?await import('./side-shares.mjs'):
  process.argv.includes('--side-columns')?await import('./side-columns.mjs'):
  process.argv.includes('--closing-prose')?await import('./closing-prose.mjs'):
  process.argv.includes('--closing-insets')?await import('./closing-insets.mjs'):
  process.argv.includes('--tall-notes')?await import('./tall-notes.mjs'):
  process.argv.includes('--last-notes')?await import('./last-notes.mjs'):
  process.argv.includes('--note-cuts')?await import('./note-cuts.mjs'):
  process.argv.includes('--note-modes')?await import('./note-modes.mjs'):
  process.argv.includes('--column-notes')?await import('./column-notes.mjs'):
  process.argv.includes('--columns')?await import('./columns.mjs'):
  process.argv.includes('--nested-cuts')?await import('./nested-cuts.mjs'):
  process.argv.includes('--box-cuts')?await import('./box-cuts.mjs'):
  process.argv.includes('--insets')?await import('./insets.mjs'):
  process.argv.includes('--closing')?await import('./closing.mjs'):
  process.argv.includes('--emphasis')?await import('./emphasis.mjs'):
  process.argv.includes('--statements')?await import('./statement-pages.mjs'):
  process.argv.includes('--callout-pages')?await import('./callout-pages.mjs'):undefined;
const input=tabs?tabs.callouts(sample):process.argv.includes('--projects')?await (await import('./projects.mjs')).projects(sample):
  process.argv.includes('--principal')?(await import('./principal.mjs')).pages(sample):
  process.argv.includes('--recover')?(await import('./recover.mjs')).recoveries(sample):
  process.argv.includes('--trims')?await (await import('./trims.mjs')).trims(sample):
  process.argv.includes('--breaks')?(await import('./cases.mjs')).designs(sample,'breaks'):
  process.argv.includes('--short')?(await import('./cases.mjs')).designs(sample,'short'):
  process.argv.includes('--middle')?(await import('./cases.mjs')).designs(sample,'middle'):
  process.argv.includes('--grids')?(await import('./space.mjs')).grids(sample):
  process.argv.includes('--inside')?(await import('./space.mjs')).inside(sample):
  process.argv.includes('--space')?(await import('./space.mjs')).spaces(sample,process.argv.includes('--invalid')):
  process.argv.includes('--runs')?(await import('./cases.mjs')).designs(sample,'runs'):
  process.argv.includes('--panels')?(await import('./cases.mjs')).designs(sample,'panels'):
  process.argv.includes('--keepers')?(await import('./cases.mjs')).designs(sample,'keepers'):
  process.argv.includes('--titles')?(await import('./cases.mjs')).designs(sample,'titles'):
  process.argv.includes('--labels')?(await import('./cases.mjs')).designs(sample,'labels'):
  process.argv.includes('--limits')?(await import('./cases.mjs')).designs(sample,'limits'):
  process.argv.includes('--design')?(await import('./cases.mjs')).designs(sample):mixed();
capture('mixed',input,(_,row,time)=>{
  missing.clear();
  const {markdown,resources,config,at,inspectMixed:{start,insert},key}=row;
  assert.equal(Buffer.byteLength(markdown.slice(0,at)),start);
  const edited=markdown.slice(0,at)+insert+markdown.slice(at);
  const check=(name,text)=>{
    const build=()=>p.buildDocument({markdown:text,resources},config);
    const doc=build();
    if(process.argv.includes('--verify-breaks'))verifyTitle(doc,text,key);
    const extract=tabs?tabs.placed:project;
    const expected=extract(doc);
    if(!doc.converged)console.warn('unsettled',name,key);
    assert.deepEqual(extract(time(name,build)),expected,key);
    assert.deepEqual([...missing],[],key);
    return expected;
  };
  return [check('compose',markdown),check('changed',edited)];
});
