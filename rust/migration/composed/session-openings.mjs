// Compare the previous edition's reading and geometry with the live
// retained projection. The original host traces stay outside this path.
import {strict as assert} from 'node:assert';
import {cases as initials} from './initials.mjs';
import {cases as sinks} from './sinks.mjs';
import {cases as symbols} from './symbols.mjs';

function source(r,markdown,name){
  assert.ok(r,name+' source');
  const {start,end}=r;
  const bytes=Buffer.from(markdown);
  assert.equal(bytes.subarray(start.utf8,end.utf8).toString('utf8'),markdown.slice(start.utf16,end.utf16),name+' source');
}

function check(cap,f,ref,markdown,config,page,name){
  const [text,size,width,x,baseline,lines,sink,start,end,plain,word,rest,mark]=ref;
  const letter=f.lines[cap.letter];
  const near=(a,b,k)=>assert.ok(Math.abs(a-b)<1e-6,name+' '+k+' '+a+' vs '+b);
  assert.deepEqual([letter.role,letter.text,cap.lines,cap.sink,cap.word,cap.wordRest,cap.plain],
    ['initial',text,lines,sink,word,rest,plain],name);
  assert.deepEqual([cap.source.start.utf16,cap.source.end.utf16],[start,end],name);
  assert.equal(f.lines.filter(l=>l.role==='initial').length,1,name);
  assert.equal(f.lines.filter(l=>l.role==='hanging').length,mark?1:0,name);
  assert.equal(f.lines.filter(l=>l.role==='other').length,0,name);
  assert.equal(letter.glyphs.length,letter.glyphCount,name);
  assert.ok(letter.glyphCount>0,name);
  for(const s of [cap.source,letter.source])source(s,markdown,name);
  // 1.x stores logical inline coordinates. The two RTL locales in
  // these controls also mirror the sheet without an explicit direction.
  const mirrored=config.direction?config.direction==='rtl':['he','ar'].includes(config.locale);
  const inline=l=>mirrored?page.trim[0]+page.trim[2]-l.origin[0]-l.advance:l.origin[0];
  near(letter.runs[0].size,size,'size');
  near(letter.advance,width,'width');
  near(inline(letter),x,'inline');
  near(letter.baseline,baseline,'baseline');
  if(mark){
    const hung=f.lines[cap.hanging];
    source(hung.source,markdown,name);
    assert.deepEqual([hung.role,hung.text],['hanging',mark[0]],name);
    near(inline(hung),mark[1],'hanging inline');
    near(hung.baseline,mark[2],'hanging baseline');
    near(hung.advance,mark[3],'hanging width');
  }else{
    assert.equal(cap.hanging,null,name);
  }
}

export function fontRequests(data,fixture){
  const list=[];
  for(const [family,file] of [['EB Garamond','EBGaramond'],['Open Sans','OpenSans']]){
    for(const style of ['400','400i','700','700i',...(file==='OpenSans'?['600']:[])]){
      const key=file+'-'+style;
      data[key]??=fixture('packages/postext-cli/fonts/'+key+'.ttf');
      list.push([{op:'font',family,weight:parseInt(style,10),italic:style.endsWith('i')},key]);
    }
  }
  return list;
}

export function openingCases(cases,data,fixture,checks){
  const refs=fixture('rust/migration/baseline/composed/session-openings.ndjson')
    .toString('utf8').trim().split('\n').map(l=>JSON.parse(l));
  const inputs={initials:initials(),sinks:sinks(),symbols:symbols()};
  const fonts=fontRequests(data,fixture);
  assert.equal(refs.length,226);
  for(const {suite,key,notes,pages} of refs){
    const {config,markdown}=inputs[suite].find(c=>c.key===key);
    const name=suite+'-'+key;
    assert.ok(!Object.hasOwn(cases,name),name);
    data[name]=markdown;
    cases[name]=[...fonts,[{op:'open',config,locale:config.locale??'en',fontFallback:'declared'},name],
      [{op:'compose'}],[{op:'diagnostics'}],...pages.map((p,page)=>[{op:'page',page,glyphs:p.length>0}])];
    checks.push(reference=>{
      const records=reference[name];
      for(const row of records)assert.ok(!row?.failure,name+' '+row?.message);
      const [,summary,findings,...actual]=records.slice(fonts.length);
      assert.equal(summary.pages,pages.length,name+' pages');
      const notices=[];
      for(const [i,caps] of pages.entries()){
        const page=actual[i];
        const fragments=page.fragments.filter(f=>f.opening?.initial);
        assert.equal(fragments.length,caps.length,name+' page '+i+' initials');
        for(const [j,ref] of caps.entries()){
          const f=fragments[j];
          check(f.opening.initial,f,ref,markdown,config,page,name+' '+i+'/'+j);
        }
        for(const f of page.fragments){
          const n=f.opening?.notice;
          if(n)notices.push([n.reason,n.handling,n.lines,i]);
        }
      }
      assert.deepEqual(notices,notes.map(n=>n.slice(0,4)),name+' notices');
      const diagnostics=findings.filter(d=>d.code==='dropCap');
      assert.deepEqual(diagnostics.map(d=>[d.page,d.source.start.utf16,d.source.end.utf16]),notes.map(n=>n.slice(3)),name+' diagnostics');
      for(const d of diagnostics)source(d.source,markdown,name);
    });
  }
}

export function compareOpenings(library,fixture,replay,addCases=openingCases){
  const cases={},data={},checks=[];
  addCases(cases,data,fixture,checks);
  const inputs=Object.fromEntries(Object.entries(data).map(([k,v])=>[k,Buffer.from(v).toString('base64')]));
  const transcript=replay(library,{cases,inputs}),errors=[];
  for(const check of checks){
    try{check(transcript);}catch(e){errors.push(e.message.split('\n')[0]);}
  }
  return {total:checks.length,errors};
}

export function checkOpeningApi(library,face){
  const session=library.session();
  try{
    assert.equal(session.capabilities().paragraphOpenings,true);
    const {config,markdown}=initials().find(c=>c.key==='hang');
    session.registerFont(face,{family:'EB Garamond'});
    assert.throws(()=>session.open(markdown,{config,fontFallback:'wrong'}),e=>e.code==='configuration');
    session.open(markdown,{config,fontFallback:'declared'});
    session.compose();
    const page=session.page(0);
    const index=page.fragments.findIndex(f=>f.opening);
    assert.ok(index>=0);
    const f=session.fragment(0,index);
    const before=session.opening(0,index,0);
    assert.deepEqual(before,f.opening);
    assert.deepEqual(before,page.fragments[index].opening);
    const {letter,hanging,source:span}=before.initial;
    assert.equal(f.lines[letter].text,'H');
    assert.equal(f.lines[hanging].text,'“‘');
    assert.equal(markdown.slice(span.start.utf16,span.end.utf16),'“‘H');
    const start=f.lines[letter].source.start.utf16;
    const edit={chapter:0,start,end:start+1,text:'W',unit:'utf16'};
    const preview=session.preview(edit);
    assert.equal(preview.opening.initial.letter.text,'W');
    assert.equal(preview.opening.initial.hanging.text,'“‘');
    assert.equal(preview.opening.initial.source,null);
    assert.deepEqual(session.opening(0,index,0),before);
    session.edit(edit);
    assert.throws(()=>session.opening(0,index,0),e=>e.code==='stale-revision');
    assert.equal(session.opening(0,index,1).initial.word,'“‘Walf');
    assert.throws(()=>session.opening(0,9999),e=>e.code==='invalid-position');
  }finally{session.close();}
}
