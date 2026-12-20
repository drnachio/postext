// Compare one 1.x slot projection against each Rust session. Keep the
// edit and a clean composition of the changed source as distinct cases.
import { strict as assert } from 'node:assert';
import { cases as refits } from './refit.mjs';
import { cases as inherited } from './inherit.mjs';

function checkPage(page,control,name) {
  const actual=page.composed.frames;
  assert.equal(actual.length,control.frames.length,name);
  for(const [i,[slot,start,end,...values]] of control.frames.entries()){
    const frame=actual[i];
    const label=name+' '+slot;
    assert.equal(frame.name,slot,label);
    assert.deepEqual([frame.source?.start.utf16??null,frame.source?.end.utf16??null],[start,end],label);
    const geometry=[...frame.rect,frame.scale,frame.overflow];
    assert.equal(geometry.length,values.length,label);
    values.forEach((v,j)=>assert.ok(Math.abs(geometry[j]-v)<1e-6,label+' '+j+' '+geometry[j]+' vs '+v));
  }
}

function change(before,after) {
  // The repeated captions are ASCII. Select the smallest one-piece edit.
  let start=0,end=before.length,tail=after.length;
  assert.notEqual(before,after);
  while(start<Math.min(end,tail)&&before[start]===after[start])start++;
  while(end>start&&tail>start&&before[end-1]===after[tail-1]){end--;tail--;}
  return [{op:'edit',chapter:0,start,end,unit:'utf16',revision:0},after.slice(start,tail)];
}

export function boxCases(cases,data,fixture,checks) {
  const controls=fixture('rust/migration/baseline/composed/session-boxes.ndjson')
    .toString('utf8').trim().split('\n').map(line=>JSON.parse(line));
  const inputs={refit:refits(),inherit:inherited()};
  assert.equal(controls.length,100);
  for(const control of controls){
    const {suite,key,issues}=control;
    const name=suite+'-'+key;
    assert.ok(!Object.hasOwn(cases,name),name);
    const {markdown,config}=inputs[suite].find(c=>c.key===key);
    data[name]=markdown;
    const steps=cases[name]=[[{op:'font',family:'EB Garamond'},'face'],
      [{op:'font',family:'EB Garamond',italic:true},'frameItalic'],
      [{op:'open',config,locale:'en'},name],[{op:'compose'}],[{op:'page',page:0}]];
    if(issues)steps.push([{op:'diagnostics'}]);
    const second=suite==='refit'&&key.endsWith('-original')?key.replace('-original','-second'):null;
    if(second){
      const after=inputs.refit.find(r=>r.key===second);
      assert.deepEqual(config,after.config,name);
      const [edit,insert]=change(markdown,after.markdown);
      data[name+'-insert']=insert;
      steps.push([edit,name+'-insert'],[{op:'page',page:0,revision:1}]);
    }
    checks.push(reference=>{
      const records=reference[name];
      for(const row of records)assert.ok(!row?.failure,name+' '+row?.message);
      assert.equal(records[3].pages,1,name);
      checkPage(records[4],control,name);
      if(issues){
        const findings=records[5].filter(d=>d.code.startsWith('calloutStyleExtends'));
        assert.deepEqual(findings.map(d=>d.code),issues.map(([code])=>code),name);
        for(const [i,[,path,value,suggestion]] of issues.entries()){
          const ptr=path.replace(/^calloutStyles\[(\d+)\]\.extends$/,'/calloutStyles/$1/extends');
          for(const field of [ptr,value,suggestion].filter(Boolean)){
            assert.ok(findings[i].message.includes(field),name+' '+field);
          }
        }
      }
      if(second){
        const clean=reference['refit-'+second][4];
        assert.deepEqual(records[6].composed,clean.composed,name);
        assert.deepEqual(records[6].fragments,clean.fragments,name);
      }
    });
  }
}
