// Collect the 1.x coordinator's actual decisions. Check that the tap
// leaves the final projection equal to the independent untapped build.
import assert from 'node:assert/strict';
import {readFileSync,writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {p,missing,hash} from './faces.mjs';
import {project} from './projection.mjs';

const [path,output,mode]=process.argv.slice(2);
const records=name=>readFileSync(join(path,'mixed-'+name+'.jsonl'),'utf8').trim().split('\n').map(s=>JSON.parse(s));
const inputs=records('inputs'),expected=records('results');
assert.equal(inputs.length,expected.length);
const history={};
let total=0,maximum=0;
for(const [i,row] of inputs.entries()){
  const {key,config,resources,markdown,inspectMixed:{insert},at}=row;
  const control=expected[i];
  assert.equal(key,control.key);
  history[key]=[markdown,markdown.slice(0,at)+insert+markdown.slice(at)].map((text,j)=>{
    const trace=[];
    missing.clear();
    globalThis.__postextPassTap=({pass,doc,hints})=>{
      const caps=[...hints.bandCaps??[]].map(([end,c])=>[
        end,c.startContentIndex,c.startPart,c.startVisit??0,c.lines,c.retries
      ]);
      const extra=[...hints.balanceExtraPx??[]];
      const frames=doc.pages.map(page=>page.columns.map(c=>[
        c.bbox.y,c.bbox.height,c.bbox.height-c.availableHeight,c.blocks.length
      ]));
      trace.push({pass,caps,extra,frames});
    };
    let doc;
    try{doc=p.buildDocument({markdown:text,resources},config);}
    finally{delete globalThis.__postextPassTap;}
    assert.deepEqual([...missing],[],key);
    assert.deepEqual(project(doc),control.control[j],key);
    assert(trace.length);
    total+=trace.length;
    maximum=Math.max(maximum,trace.length);
    // Keep individual pass receipts and the complete records for the
    // title and panel cases that isolate the shared retry count.
    const detailed=/\/(1|2)\/balanced\/(60\/run|108\/(one|split|run)|204\/(one|long))$/.test(key);
    return {passes:trace.length,converged:doc.converged,sha256:hash(JSON.stringify(trace)),...(detailed&&j===0?{trace}:{})};
  });
}
const result={documents:inputs.length,total,maximum,history};
if(mode==='--check')assert.deepEqual(result,JSON.parse(readFileSync(output,'utf8')));
else{
  assert.equal(mode,undefined);
  writeFileSync(output,JSON.stringify(result,null,2)+'\n',{flag:'wx'});
}
console.log(p.activeEngineKind(),result.documents,total,maximum);
