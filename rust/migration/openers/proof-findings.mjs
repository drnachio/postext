// Recheck both warning streams independently of the archived page
// projections. Keep the original hosts' diagnostics even when Rust
// reports a corresponding finding through a different API.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {p,missing} from './faces.mjs';

const [folder,cargo,bare,group='closing']=process.argv.slice(2);
assert(['closing','insets'].includes(group));
const {placed}=group==='closing'?await import('./closing.mjs'):await import('./insets.mjs');
const records=path=>readFileSync(path,'utf8').trimEnd().split('\n').map(line=>JSON.parse(line));
const host=p.activeEngineKind();
const read=name=>records(join(folder,host,'mixed-'+name+'.jsonl'));
const inputs=read('inputs'),reference=read('results');
const direct=records(cargo),other=records(bare);
for(const run of [reference,direct,other])assert.deepEqual(run.map(t=>t.key),inputs.map(t=>t.key));
assert.equal(inputs.length,group==='closing'?63:96);
if(group==='closing')await p.initMathEngine();
const counts={states:0,regular:0,content:0,rust:0,equal:0};
const notes={};
for(const [i,row] of inputs.entries()){
  const {key,config,resources,markdown,at,inspectMixed:{insert}}=row;
  const edited=markdown.slice(0,at)+insert+markdown.slice(at);
  for(const [j,text] of [markdown,edited].entries()){
    missing.clear();
    const doc=p.buildDocument({markdown:text,resources},config);
    assert.deepEqual([...missing],[],key);
    assert.deepEqual(placed(doc),reference[i].control[j],key);
    assert.deepEqual(direct[i].control[j],other[i].control[j],key);
    const regular=(doc.warnings??[]).map(w=>w.code??w.kind??String(w));
    const content=(doc.contentWarnings??[]).map(w=>w.kind);
    const rust=direct[i].control[j].warnings;
    counts.states++;
    counts.regular+=regular.length;
    counts.content+=content.length;
    counts.rust+=rust.length;
    counts.equal+=Number(JSON.stringify([...regular,...content].sort())===JSON.stringify([...rust].sort()));
    if(regular.length||content.length||rust.length)notes[key+'/'+j]={regular,content,rust,
      ...(doc.warnings?.length?{placement:doc.warnings}:{}),
      ...(doc.contentWarnings?.length?{findings:doc.contentWarnings}:{})};
  }
}
console.log(JSON.stringify({counts,notes},null,2));
