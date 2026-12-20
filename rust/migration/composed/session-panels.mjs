// Compare the previous edition's logical fields against protocol 1's
// fitted physical geometry. Rotation is independent of writing mode.
import {strict as assert} from 'node:assert';
import {cases as ribbons} from './ribbons.mjs';
import {cases as fit} from './ribbonfit.mjs';

const near=(x,y,n)=>assert.ok(Math.abs(x-y)<1e-6,n+' '+x+' vs '+y);

function checkFrame(f,[slot,scale,x,y,tab,labels,titles],config,name){
  assert.equal(f.name,slot,name);
  near(f.scale,scale,name);
  const [left,top,width]=f.rect;
  const vertical=f.writing==='vertical-rl';
  const mirror=!vertical&&config.direction==='rtl';
  const inline=(a,b,w)=>vertical?b-top:mirror?left+width-a-w:a-left;
  const block=(a,b,w)=>vertical?left+width-a-w:b-top;
  if(tab){
    const [a,b,w,h]=f.panel.surfaces.at(-1).bounds;
    near(inline(a,b,w),(tab.x-x)*scale,name);
    near(block(a,b,w),(tab.y-y)*scale,name);
    near(vertical?h:w,tab.width*scale,name);
    near(vertical?w:h,tab.height*scale,name);
  }
  for(const [kind,lines,ref]of [['label',f.panel.label?[f.panel.label]:[],labels],['title',f.panel.title,titles]]){
    assert.equal(lines.length,ref.length,name);
    for(const [i,[text,start,advance,baseline]] of ref.entries()){
      const l=lines[i],label=name+' '+slot+' '+kind+' '+i;
      assert.equal(l.text,text.trimEnd(),label);
      assert.equal(l.role,'generated',label);
      assert.equal(l.source,null,label);
      assert.equal(l.glyphCount,l.glyphs.length,label);
      assert.ok(l.glyphCount>0,label);
      const [a,b]=l.origin;
      near(inline(a,b,l.advance),(start-x)*scale,label+' start');
      near(l.advance,advance*scale,label+' advance');
      const size=(kind==='label'?24:27)*scale;
      for(const run of l.runs)near(run.size,size,label+' size');
      const base=vertical?left+width-l.baseline+size*0.38:l.baseline-top;
      near(base,(baseline-y)*scale,label+' baseline');
    }
  }
}

export function panelCases(cases,data,fixture,checks){
  const refs=fixture('rust/migration/baseline/composed/session-panels.ndjson')
    .toString('utf8').trim().split('\n').map(l=>JSON.parse(l));
  const inputs={ribbons:ribbons(),ribbonfit:fit()};
  assert.equal(refs.length,210);
  for(const {suite,key,frames} of refs){
    const {config,markdown}=inputs[suite].find(c=>c.key===key);
    const name=suite+'-'+key;
    assert.ok(!Object.hasOwn(cases,name),name);
    data[name]=markdown;
    cases[name]=[[{op:'font',family:'EB Garamond'},'face'],
      [{op:'open',config,locale:'en'},name],[{op:'compose'}],[{op:'page',page:0,glyphs:true}]];
    checks.push(reference=>{
      const records=reference[name];
      for(const row of records)assert.ok(!row?.failure,name+' '+row?.message);
      assert.equal(records[2].pages,1,name);
      const result=records[3].composed.frames;
      assert.equal(result.length,frames.length,name);
      for(const [i,frame] of result.entries())checkFrame(frame,frames[i],config,name);
    });
  }
}

// Standalone check for an older session library, including one where
// frameTextAt is not available. Reuse the same checks as session-diff.
export function comparePanels(library,fixture,replay){
  const cases={},data={face:fixture('packages/postext-cli/fonts/EBGaramond-400.ttf')},checks=[];
  panelCases(cases,data,fixture,checks);
  const inputs=Object.fromEntries(Object.entries(data).map(([k,v])=>[k,Buffer.from(v).toString('base64')]));
  const transcript=replay(library,{cases,inputs}),errors=[];
  for(const check of checks){
    try{check(transcript);}catch(e){errors.push(e.message);}
  }
  return {total:checks.length,errors};
}
