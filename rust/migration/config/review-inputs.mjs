// Read unmodified inputs.ndjson files from the composition corpus.
// Compare spelling independently of a successful layout or a font install.
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
import {spawnSync} from 'node:child_process';
const require=createRequire(new URL('../../../packages/postext-cli/package.json',import.meta.url));
const p=await import(pathToFileURL(require.resolve('postext')));
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
const [probe,...paths]=process.argv.slice(2);
assert.ok(paths.length,'supply the config_keys executable and the captured input files');
const counts=new Map();
let documents=0;
let flagged=0;
for(const path of paths){
  const rows=readFileSync(path,'utf8').trim().split('\n').map(line=>JSON.parse(line));
  const result=spawnSync(probe,['--review'],{
    input:rows.map(({key,config})=>JSON.stringify({key,config})).join('\n')+'\n',
    env:{PATH:''},encoding:'utf8',maxBuffer:64*1024*1024,
  });
  assert.ifError(result.error);
  assert.equal(result.status,0,result.stderr);
  const actual=result.stdout.trim().split('\n').map(line=>JSON.parse(line));
  assert.equal(actual.length,rows.length,path);
  for(const [i,{key,config}] of rows.entries()){
    const found=p.collectConfigWarnings(config).filter(w=>w.kind==='unknownConfigKey');
    const fields=found.map(w=>[w.path,w.value,w.suggestion??null,p.formatWarning(w)]);
    assert.deepEqual(actual[i],{key,fields},path+' '+key);
    for(const w of found)counts.set(w.path,(counts.get(w.path)??0)+1);
    documents++;
    if(fields.length)flagged++;
  }
}
console.log(JSON.stringify({profiles:paths.length,documents,flagged,counts:Object.fromEntries(counts)}));
