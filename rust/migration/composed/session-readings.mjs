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
    assert.ok(!Object.is(part.dx,-0)&&!Object.is(part.dy,-0),name+' signed zero');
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
  uprightEdits(cases,data,inputs[0].config,checks);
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
      const missing=actual.flatMap(([,l])=>l.glyphs.filter(g=>g[0]===0).map(g=>l.text.slice(g[1],g[2])));
      assert.deepEqual(missing,key.startsWith('jis-')?['日']:[],name+' missing base glyphs');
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


// Preserve the original characters through a switch between two
// fullwidth pairs. Both the punctuation and the number use one cell.
function uprightEdits(cases,data,config,checks){
  const before='本の！？本12本', after='本の？！本12本';
  data.uprightSource=before;
  data.uprightReplacement='？！';
  for(const writingMode of ['vertical-rl','vertical-lr']){
    const settings=structuredClone(config);
    settings.layout.writingMode=writingMode;
    const name='upright-'+writingMode;
    const line={op:'line',page:0,fragment:0,line:0,glyphs:true};
    const edit={chapter:0,start:2,end:4,unit:'utf16',revision:0};
    cases[name]=[[{op:'font',family:'Noto Serif JP'},'readingFace'],
      [{op:'open',config:settings,locale:'ja'},'uprightSource'],[{op:'compose'}],
      [line],[{op:'preview',...edit},'uprightReplacement'],[line],
      [{op:'edit',...edit},'uprightReplacement'],[{...line,revision:1}],[{op:'source',chapter:0}]];
    checks.push(reference=>{
      const [,,,old,preview,same,update,current,source]=reference[name];
      assert.equal(Buffer.from(source.base64,'base64').toString('utf8'),after,name);
      assert.deepEqual(old,same,name);
      assert.equal(preview.preservesFlow,true,name);
      assert.equal(update.reflow,'paragraph',name);
      assert.equal(update.damage.length,1,name);
      for(const [row,text,ids] of [[old,before,[2,15]],[current,after,[15,2]]]){
        assert.equal(row.writing,writingMode,name);
        assert.equal(row.text,text,name);
        assert.deepEqual(row.glyphs.map(g=>g[0]),[236,120,...ids,236,6,7,236],name);
        const em=row.runs[0].size;
        for(const [index,cell] of [0,1,2,2,3,4,4,5].entries()){
          const g=row.glyphs[index];
          assert.deepEqual(g.slice(1,5),[index,index+1,index,index+1],name);
          assert.ok(Math.abs(g[6]-(cell+0.88)*em)<1e-8,name);
        }
        assert.ok(row.runs.every(r=>r.rotation===0),name);
        const groups=row.runs.filter(r=>r.glyphs[1]-r.glyphs[0]===2);
        assert.deepEqual(groups.map(r=>r.glyphs),[[2,4],[5,7]],name);
        assert.equal(groups[0].scale[0],1,name);
        assert.ok(groups[1].scale[0]<1,name);
      }
    });
  }
}

// The first reading on the printed page is せん. Exercise its centre
// in physical space. Verify the hit and selection against the actual ink.
export function readingEdits(cases,data,fixture,checks){
  const media=readingInputs(fixture)[0];
  data.readingChange='せ';
  for(const [writingMode,x,y] of [['horizontal-tb',146,70],['vertical-rl',537,146],['vertical-lr',63,146]]){
    const config=structuredClone(media.config);
    config.layout.writingMode=writingMode;
    const name='reading-edit-'+writingMode;
    const start=media.markdown.indexOf('せん');
    const edit={chapter:0,start,end:start+2,unit:'utf16',revision:0};
    const row={page:0,fragment:0,line:0};
    const query={op:'readings',...row,revision:0};
    const anchor={chapter:0,utf8:7,utf16:3},focus={chapter:0,utf8:10,utf16:4};
    cases[name]=[[{op:'font',family:'Noto Serif JP'},'readingFace'],
      [{op:'open',config,locale:'ja'},'readings-book-h'],[{op:'compose'}],
      [{op:'line',...row,glyphs:true}],[query],[{op:'hit',page:0,x,y}],
      [{op:'select',selections:[{anchor,focus}]}],[{op:'preview',...edit},'readingChange'],
      [query],[{op:'edit',...edit},'readingChange'],[query],[{...query,revision:1}],
      [{op:'line',...row,glyphs:true,revision:1}],[{op:'diagnostics'}]];
    checks.push(reference=>{
      const [,,,line,before,hit,selection,trial,same,update,stale,after,placed,issues]=reference[name];
      assert.deepEqual(line.readings,before,name);
      assert.equal(before[0].text,'せん',name);
      assert.deepEqual(hit.source,before[0].source,name);
      assert.equal(hit.target.caret.writing,writingMode,name);
      const [u,v,w,h]=before[0].ink;
      assert.deepEqual(hit.bounds,[line.origin[0]+u,line.origin[1]+v,w,h],name);
      assert.ok(selection.some(s=>s.bounds[0]<=x&&s.bounds[1]<=y&&
        s.bounds[0]+s.bounds[2]>=x&&s.bounds[1]+s.bounds[3]>=y),name+' selection');
      assert.deepEqual(same,before,name);
      assert.equal(trial.preservesFlow,true,name);
      assert.equal(update.reflow,'paragraph',name);
      assert.equal(update.damage.length,1,name);
      assert.equal(stale.failure,'stale-revision',name);
      assert.equal(after[0].text,'せ',name);
      assert.deepEqual(after.map(r=>({...r,source:null})),trial.lines[0].readings,name);
      assert.equal(placed.text,line.text,name);
      assert.deepEqual(placed.readings,after,name);
      assert.deepEqual(issues,[],name);
    });
  }
}

export function checkReadingApi(library,fixture){
  const s=library.session();
  try{
    assert.equal(s.capabilities().rubyReadings,true);
    const {config,markdown}=readingInputs(fixture)[0];
    s.registerFont(fixture(jpFace),{family:'Noto Serif JP'});
    s.open(markdown,{config,locale:'ja'});
    s.compose();
    const before=s.readings(0,0,0);
    assert.deepEqual(before,s.line(0,0,0,true).readings);
    assert.equal(s.line(0,0,0).readings,undefined);
    assert.equal(before.length,3);
    const start=markdown.indexOf('せん');
    const change={chapter:0,start,end:start+2,text:'せ'};
    const trial=s.preview(change);
    assert.deepEqual(s.readings(0,0,0),before);
    s.edit(change);
    assert.throws(()=>s.readings(0,0,0,0),e=>e.code==='stale-revision');
    assert.throws(()=>s.readings(0,0,999),e=>e.code==='invalid-position');
    assert.deepEqual(s.readings(0,0,0).map(r=>({...r,source:null})),trial.lines[0].readings);
  }finally{s.close();}
}
