// The control files keep the original 1.x fields separate from the
// complete protocol replies. Recreate them with session-records.py.
import {strict as assert} from 'node:assert';
import {contentsCases,checkContentsApi} from './session-contents.mjs';
import {divisionCases} from './session-word-cuts.mjs';
import {readingCases,readingEdits} from './session-readings.mjs';
import {alignedCases,checkAlignedApi} from './session-aligned.mjs';
import {openingCases,checkOpeningApi} from './session-openings.mjs';
import {panelCases,panelHits,checkPanelApi} from './session-panels.mjs';
import {linkedEdits} from './session-linked.mjs';
import {boxCases} from './session-boxes.mjs';
import {cases as placements} from './modular.mjs';
import {cases as folios} from './pagemarks.mjs';
import {cases as terminals} from './terminal.mjs';

const near=(x,y,name)=>assert.ok(Math.abs(x-y)<1e-6,name+' '+x+' vs '+y);
function checkModule(actual,expected,markdown,name){
  const {template,configPath,attrs={},attrSources={},rect}=expected;
  assert.equal(actual.name,expected.name,name);
  assert.equal(actual.template,template,name);
  assert.equal(actual.configPath,configPath,name);
  assert.deepEqual(actual.attrs,attrs,name);
  const span=actual.source;
  assert.ok(markdown.slice(span.start.utf16,span.end.utf16).startsWith(':::module'),name);
  assert.deepEqual(Object.keys(actual.attrSources).sort(),Object.keys(attrSources).sort(),name);
  for(const [key,{sourceStart,sourceEnd}] of Object.entries(attrSources)){
    const {start,end}=actual.attrSources[key];
    assert.deepEqual([start.utf16,end.utf16],[sourceStart,sourceEnd],name);
    assert.equal(Buffer.from(markdown).subarray(start.utf8,end.utf8).toString('utf8'),attrs[key],name);
  }
  if(!rect){
    assert.equal(actual.flowRect,null,name);
    assert.equal(actual.rect,null,name);
  }else{
    assert.equal(actual.rect.length,4,name);
    [rect.x,rect.y,rect.width,rect.height].forEach((v,i)=>near(actual.flowRect[i],v,name));
  }
}

function checkMarks(page,[label,expected],name){
  assert.equal(page.label,label,name);
  const frames=page.composed?.frames??[];
  assert.equal(frames.length,expected.length,name);
  for(const [k,[slot,from,to,lines]] of expected.entries()){
    const frame=frames[k];
    assert.equal(frame.name,slot,name);
    if(frame.ownerPage===page.index){
      assert.equal(frame.continuedFrom?.id??null,from,name);
      assert.equal(frame.continuesTo?.id??null,to,name);
    }
    const marks=frame.marks??[];
    assert.equal(marks.length,lines.length,name);
    let at=0;
    for(const box of frame.markBoxes??[]){
      const [first,end]=box.lines;
      assert.equal(first,at,name);
      assert.ok(first<end && end<=marks.length,name);
      assert.ok(box.incoming?from:to,name);
      const step=box.bounds[3]/(end-first);
      for(const [i,l] of marks.slice(first,end).entries()){
        const [text,x,y,advance,baseline]=lines[at++];
        assert.equal(l.text,text,name);
        assert.equal(l.source,null,name);
        assert.equal(l.role,'generated',name);
        near(l.origin[0],x,name);
        near(box.bounds[1]+step*i,y,name);
        near(l.advance,advance,name);
        near(l.baseline,baseline,name);
      }
    }
    assert.equal(at,lines.length,name);
  }
}

function terminalCases(cases,data,fixture,checks){
  const controls=fixture('rust/migration/baseline/composed/session-terminal.ndjson')
    .toString('utf8').trim().split('\n').map(line=>JSON.parse(line));
  const inputs=new Map(terminals().map(row=>[row.key,row]));
  assert.equal(controls.length,59);
  for(const {key,count,last,warnings} of controls){
    const name='terminal-'+key;
    const {config,markdown}=inputs.get(key);
    data[name]=Buffer.from(markdown);
    cases[name]=[[{op:'font',family:'EB Garamond'},'face'],
      [{op:'font',family:'EB Garamond',italic:true},'frameItalic'],
      [{op:'open',config,locale:'en'},name],[{op:'compose'}],
      [{op:'page',page:count-1,glyphs:key==='columns'}],[{op:'diagnostics'}]];
    checks.push(reference=>{
      const records=reference[name];
      for(const row of records)assert.ok(!row?.failure,name+' '+row?.message);
      assert.equal(records[3].pages,count,name);
      const frames=records[4].composed?.frames??[];
      assert.equal(frames.length,last.length,name);
      for(const [i,[slot,id,scale,overset]] of last.entries()){
        const frame=frames[i];
        assert.equal(frame.name,slot,name);
        assert.equal(frame.id,id,name);
        near(frame.scale,scale,name);
        near(frame.overflow,overset,name);
        assert.equal(frame.continuesTo??null,null,name);
      }
      const findings=records[5].filter(d=>['frame-overflow','frameContinuationLimit'].includes(d.code));
      assert.deepEqual(findings.map(d=>[d.code,d.page,d.source?.start.utf16??null,d.source?.end.utf16??null]),warnings,name);
      for(const {source} of findings){
        if(!source)continue;
        const {start,end}=source;
        assert.equal(Buffer.from(markdown).subarray(start.utf8,end.utf8).toString('utf8'),markdown.slice(start.utf16,end.utf16),name);
      }
    });
  }
}

export function frameCases(cases,data,fixture){
  const controls=fixture('rust/migration/baseline/composed/session-frames.ndjson')
    .toString('utf8').trim().split('\n').map(line=>JSON.parse(line));
  const inputs={modular:placements(),pagemarks:folios()};
  assert.equal(controls.length,112);
  data.frameItalic=fixture('packages/postext-cli/fonts/EBGaramond-400i.ttf');
  const checks=[];
  terminalCases(cases,data,fixture,checks);
  boxCases(cases,data,fixture,checks);
  contentsCases(cases,data,fixture,checks);
  linkedEdits(cases,data,checks);
  panelCases(cases,data,fixture,checks);
  panelHits(cases,data,checks);
  openingCases(cases,data,fixture,checks);
  alignedCases(cases,data,fixture,checks);
  readingCases(cases,data,fixture,checks);
  readingEdits(cases,data,fixture,checks);
  divisionCases(cases,data,fixture,checks);
  for(const {suite,key,pages} of controls){
    const name=suite+'-'+key;
    assert.ok(!Object.hasOwn(cases,name),name);
    const {markdown,config}=inputs[suite].find(c=>c.key===key);
    data[name]=markdown;
    const steps=cases[name]=[[{op:'font',family:'EB Garamond'},'face'],
      [{op:'font',family:'EB Garamond',italic:true},'frameItalic'],
      [{op:'open',config,locale:'en'},name],[{op:'compose'}]];
    const reads=pages.map((expected,page)=>{
      const offset=steps.length;
      const glyphs=['named','left-numbered','turn-grid','rewrap-165'].includes(key);
      steps.push([{op:'page',page,glyphs}]);
      if(suite==='modular'){
        for(const m of expected)steps.push([{op:'module',page,name:m.name}]);
        steps.push([{op:'module',page,name:'absent'}]);
      }
      return records=>{
        const reply=records[offset];
        if(suite==='pagemarks')return checkMarks(reply,expected,name);
        const placed=expected.filter(m=>m.rect);
        assert.equal(reply.composed?.pendingModules??0,expected.length-placed.length,name);
        const members=reply.composed?.modules??[];
        assert.equal(members.length,placed.length,name);
        let at=0;
        for(const [i,m] of expected.entries()){
          const actual=records[offset+1+i];
          checkModule(actual,m,markdown,name);
          if(m.rect)assert.deepEqual(actual,members[at++],name);
        }
        assert.equal(records[offset+1+expected.length],null,name);
      };
    });
    checks.push(reference=>{
      const records=reference[name];
      for(const row of records)assert.ok(!row?.failure,name+' '+row?.message);
      assert.equal(records[3].pages,pages.length,name);
      for(const read of reads)read(records);
    });
  }
  return reference=>checks.forEach(check=>check(reference));
}

export function checkFrameApi(library,face){
  checkContentsApi(library,face);
  checkPanelApi(library,face);
  checkOpeningApi(library,face);
  checkAlignedApi(library,face);
  const session=library.session();
  try{
    assert.equal(session.capabilities().composedModules,true);
    const {markdown,config}=placements().find(c=>c.key==='turn-fixed');
    session.registerFont(face,{family:'EB Garamond'});
    session.open(markdown,{config,locale:'en'});
    assert.equal(session.compose().pages,2);
    const waiting=session.module(0,'third',0);
    assert.equal(waiting.rect,null);
    assert.equal(session.page(0).composed.pendingModules,2);
    const present=session.module(1,'third');
    assert.deepEqual(present,session.page(1).composed.modules[1]);
    assert.deepEqual(present.source,waiting.source);
    assert.equal(session.module(1,'first'),null);
    const span=waiting.attrSources.tab;
    session.edit({chapter:0,start:span.start.utf16,end:span.end.utf16,unit:'utf16',text:'Lime 🌳'});
    assert.throws(()=>session.module(1,'third',0),e=>e.code==='stale-revision');
    assert.equal(session.module(0,'third',1).attrs.tab,'Lime 🌳');
    assert.equal(session.module(1,'third').attrs.tab,'Lime 🌳');
  }finally{session.close();}
}
