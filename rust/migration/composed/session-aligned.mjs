// Compare fields independently of the complete line digest. A missing
// projection must fail even when the visible text and total advance agree.
import {strict as assert} from 'node:assert';
import {casesWithPrice} from './aligned.mjs';
import {fontRequests} from './session-openings.mjs';

function check(t,expected,markdown,line,name){
  const {row,stop}=t;
  const near=(a,b,k)=>assert.ok(Math.abs(a-b)<1e-6,name+' '+k+' '+a+' vs '+b);
  assert.deepEqual([row,stop.align],[expected.row,expected.align],name+' row and alignment');
  near(stop.at,expected.at,'stop');
  near(stop.start,expected.x,'logical start');
  near(stop.end,expected.end,'logical end');
  const {source}=stop;
  assert.ok(source,name+' field source');
  const raw=markdown.slice(source.start.utf16,source.end.utf16);
  assert.equal(Buffer.from(markdown).subarray(source.start.utf8,source.end.utf8).toString('utf8'),raw,name);
  assert.match(raw,/^(?:\t+|:tab(?:\{[^}]*\})?)$/u,name+' authored field');
  assert.ok(source.start.utf8>=line.source.start.utf8&&source.end.utf8<=line.source.end.utf8,name+' inside row');
  assert.ok(Number.isInteger(stop.offset)&&stop.offset>=0,name+' offset');
  assert.ok(Number.isFinite(stop.x),name+' visual position');
  if(!expected.leader){
    assert.equal(stop.leader,null,name+' extra leader');
    return;
  }
  const [kind,text,start,width]=expected.leader;
  const l=stop.leader;
  assert.deepEqual([l.kind,l.text],[kind,text],name+' leader');
  near(l.start,start,'leader start');
  near(l.width,width,'leader width');
  assert.ok(l.x>=stop.x-1e-6&&l.x+l.width<=stop.x+stop.end-stop.start+1e-6,name+' leader outside field');
}

export function alignedCases(cases,data,fixture,checks){
  const refs=fixture('rust/migration/baseline/composed/session-aligned.ndjson')
    .toString('utf8').trim().split('\n').map(l=>JSON.parse(l));
  const imported=refs.find(r=>r.input);
  const inputs=casesWithPrice({key:imported.key,...imported.input});
  const faces=fontRequests(data,fixture);
  assert.equal(refs.length,135);
  assert.deepEqual(refs.map(r=>r.key),inputs.map(r=>r.key));
  for(const [i,{key,notes,pages}] of refs.entries()){
    const {config,markdown}=inputs[i];
    const fonts=key==='idml-stops'?[...faces,...['Georgia','Minion Pro'].flatMap(family=>
      faces.filter(([r])=>r.family==='EB Garamond').map(([r,n])=>[{...r,family},n]))]:faces;
    const name='aligned-'+key;
    assert.ok(!Object.hasOwn(cases,name),name);
    data[name]=markdown;
    cases[name]=[...fonts,[{op:'open',config,locale:'en'},name],[{op:'compose'}],[{op:'diagnostics'}],
      ...pages.map((_,page)=>[{op:'page',page,glyphs:true}])];
    checks.push(reference=>{
      const records=reference[name];
      for(const row of records)assert.ok(!row?.failure,name+' '+row?.message);
      const [,summary,findings,...actual]=records.slice(fonts.length);
      assert.equal(summary.pages,pages.length,name+' pages');
      const warnings=findings.filter(d=>d.code==='tabInVerticalText');
      assert.deepEqual(warnings.map(d=>[d.source.start.utf16,d.source.end.utf16]),notes,name+' warnings');
      for(const [p,frames] of pages.entries()){
        const {fragments,composed}=actual[p];
        assert.equal(composed.frames.length,frames.length,name+' frames');
        for(const [j,[slot,expected]] of frames.entries()){
          const frame=composed.frames[j];
          assert.equal(frame.name,slot,name+' frame');
          const lines=fragments.slice(...frame.fragments).flatMap(f=>f.lines).filter(l=>l.role==='body');
          const fields=lines.flatMap((l,row)=>(l.tabs??[]).map(stop=>({row,stop})));
          assert.equal(fields.length,expected.length,name+' '+slot+' field count');
          for(const [k,t] of fields.entries())check(t,expected[k],markdown,lines[t.row],name+' '+slot+'/'+k);
        }
      }
    });
  }
}

export function checkAlignedApi(library,face){
  const session=library.session();
  try{
    assert.equal(session.capabilities().tabStops,true);
    const {config,markdown}=casesWithPrice({}).find(c=>c.key==='start-dots');
    session.registerFont(face,{family:'EB Garamond'});
    session.open(markdown,{config});
    session.compose();
    const before=session.tabs(0,0,0,0);
    assert.equal(before.length,1);
    assert.deepEqual(session.line(0,0,0,true).tabs,before);
    assert.deepEqual(session.fragment(0,0,true).lines[0].tabs,before);
    assert.deepEqual(session.page(0,true).fragments[0].lines[0].tabs,before);
    assert.equal(session.line(0,0,0).tabs,undefined);
    assert.equal(before[0].leader.kind,'text');
    const {start,end}=before[0].source;
    assert.equal(markdown.slice(start.utf16,end.utf16),':tab');
    const edit={chapter:0,start:start.utf16,end:end.utf16,text:':tab{at=325px leader=rule}'};
    const predicted=session.preview(edit).lines[0].tabs[0];
    assert.equal(predicted.leader.kind,'rule');
    assert.equal(predicted.source,null);
    assert.deepEqual(session.tabs(0,0,0),before);
    session.edit(edit);
    assert.throws(()=>session.tabs(0,0,0,0),e=>e.code==='stale-revision');
    const [current]=session.tabs(0,0,0,1);
    assert.equal(current.at,325);
    assert.equal(current.source.end.utf16,start.utf16+edit.text.length);
    assert.deepEqual({...current,source:null},predicted);
    assert.throws(()=>session.tabs(0,0,100),e=>e.code==='invalid-position');
    session.edit({...edit,end:current.source.end.utf16,text:''});
    assert.deepEqual(session.tabs(0,0,0),[]);
  }finally{session.close();}
}
