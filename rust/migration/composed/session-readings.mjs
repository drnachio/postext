// Check the public, retained line independently from the placement probe.
import {strict as assert} from 'node:assert';
import {jpFace,readingInputs} from './reading-inputs.mjs';

function check(r,expected,line,markdown,index,name){
  const [base,text,position,id,group,jukugo,x,width,baseWidth,rtWidth,parts]=expected;
  function near(a,b,what){
    assert.ok(Math.abs(a-b)<1e-6,name+' '+what+' '+a+' vs '+b);
  }
  assert.deepEqual([r.text,r.position,r.id,r.group,r.jukugo],
    [text,position,id,group,jukugo],name+' identity');
  assert.equal(r.language,'ja',name+' language');
  const {start,end,chapter}=r.source;
  assert.equal(chapter,0,name);
  assert.equal(markdown.slice(start.utf16,end.utf16),base,name+' base UTF-16');
  assert.equal(Buffer.from(markdown).subarray(start.utf8,end.utf8).toString('utf8'),base,name+' base UTF-8');
  assert.equal(r.base[1]-r.base[0],base.length,name+' displayed length');
  const owners=line.runs.filter(run=>run.readingIndex===index);
  const bytes=Buffer.from(line.text);
  assert.equal(owners.map(run=>bytes.subarray(...run.bytes).toString('utf8')).join(''),base,name+' run');
  near(r.start,x,'start');
  near(r.width,width,'allocated width');
  near(r.exchangeBaseWidth,baseWidth,'base width');
  near(r.readingWidth,rtWidth,'reading width');
  assert.ok(r.baseWidth>0&&r.ink[2]>0&&r.ink[3]>0,name+' ink');
  assert.equal(r.parts.length,parts.length,name+' reading fragments');
  const bounds=[];
  for(const [i,[painted,dx,dy,upright,size]] of parts.entries()){
    const part=r.parts[i];
    assert.equal(part.text,painted,name+' rendered text');
    near(part.dx,dx,'dx');
    near(part.dy,dy,'dy');
    assert.equal(part.upright,upright,name+' upright');
    const [ox,oy]=part.origin;
    assert.ok(part.glyphs.length>0&&part.glyphs.every(g=>g[0]>0),name+' missing glyph');
    let count=0;
    for(const run of part.runs){
      near(run.size,size,'size');
      assert.deepEqual(run.color,[128,39,66,255],name+' colour');
      assert.equal(run.glyphs[0],count,name+' contiguous');
      count=run.glyphs[1];
      if(run.ink){
        const [x,y,w,h]=run.ink;
        bounds.push([x+ox,y+oy,x+ox+w,y+oy+h]);
      }
    }
    assert.equal(count,part.glyphs.length,name+' length');
  }
  for(const axis of [0,1]){
    const lo=Math.min(...bounds.map(b=>b[axis]));
    const hi=Math.max(...bounds.map(b=>b[axis+2]));
    near(r.ink[axis],lo,'ink start');
    near(r.ink[axis+2],hi-lo,'ink extent');
  }
}

export function readingCases(cases,data,fixture,checks){
  const refs=fixture('rust/migration/baseline/composed/session-readings.ndjson')
    .toString('utf8').trim().split('\n').map(l=>JSON.parse(l));
  const inputs=readingInputs(fixture);
  assert.equal(refs.length,42);
  assert.deepEqual(refs.map(r=>r.key),inputs.map(r=>r.key));
  data.readingFace=fixture(jpFace);
  for(const [i,{key,pages,lines}] of refs.entries()){
    const {config,markdown}=inputs[i];
    const name='readings-'+key;
    assert.ok(!Object.hasOwn(cases,name),name);
    data[name]=markdown;
    cases[name]=[[{op:'font',family:'Noto Serif JP'},'readingFace'],
      [{op:'open',config,locale:'ja'},name],[{op:'compose'}],
      ...Array.from({length:pages},(_,page)=>[{op:'page',page,glyphs:true}])];
    checks.push(reference=>{
      const records=reference[name];
      for(const row of records)assert.ok(!row?.failure,name+' '+row?.message);
      assert.equal(records[2].pages,pages,name+' pages');
      const actual=records.slice(3).flatMap(p=>p.fragments.flatMap(f=>f.lines.map(l=>[p.index,l])));
      assert.equal(actual.length,lines.length,name+' line count');
      for(const [j,[page,text,readings]] of lines.entries()){
        const [sheet,line]=actual[j];
        const at=name+' line '+j;
        assert.equal(sheet,page,at+' page');
        assert.equal(line.text,text,at+' text');
        assert.equal(line.readings?.length??0,readings.length,at+' reading count');
        for(const [k,r] of readings.entries())check(line.readings[k],r,line,markdown,k,at+' pair '+k);
      }
    });
  }
}
