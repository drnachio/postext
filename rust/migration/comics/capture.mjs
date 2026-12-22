// Call the original public entry repeatedly within one process per host.
import {strict as assert} from 'node:assert';
import {mkdirSync,writeFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {join} from 'node:path';
import {pathToFileURL} from 'node:url';
import {quantiles} from '../composed/reflow-inputs.mjs';

const require=createRequire(new URL('../../../packages/postext-cli/package.json',import.meta.url));
const entry=process.argv.includes('--modules')?join(process.env.POSTEXT_LETTER_DIST,'index.js'):require.resolve('postext');
export const p=await import(pathToFileURL(entry));
const host=p.activeEngineKind();
assert.equal(host,process.env.POSTEXT_ENGINE);
const count=process.argv.includes('--smoke')?1:101;
const folder=process.argv[2];
mkdirSync(folder);

export function capture(name,inputs,measure){
  const emit=(label,records)=>writeFileSync(join(folder,name+'-'+label+'.jsonl'),
    records.map(r=>JSON.stringify(r)+'\n').join(''),{flag:'wx'});
  const data=[...inputs];
  emit('inputs',data);
  const records=data.map(row=>{
    const ms={};
    function time(label,operation,prepare) {
      const values=[];
      let last;
      for(let i=-5;i<count;i++){
        prepare?.();
        const t=performance.now();
        last=operation();
        if(i>=0)values.push(performance.now()-t);
      }
      ms[label]=quantiles(values);
      return last;
    }
    const control=measure(p,row,time);
    return {key:row.key,host,count,control,ms};
  });
  emit('results',records);
  console.log(host,name,records.length);
}
