// End-to-end public requests. Resolve only one field at a time.
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {calloutCases} from './session-fields.mjs';
import {columnCases} from './session-columns.mjs';
import {sideCases} from './session-side.mjs';

const require=createRequire(new URL('../../../packages/postext-cli/package.json',import.meta.url));
const {SessionLibrary}=await import(pathToFileURL(require.resolve('postext/session')));
const [wasm,addon,...args]=process.argv.slice(2);
const legacy=args.includes('--before');
const fixture=f=>readFileSync(new URL('../../../packages/postext-cli/fonts/'+f,import.meta.url));
const cases={},data={face:fixture('EBGaramond-400.ttf'),title:fixture('OpenSans-700.ttf')};
const columns=args.includes('--columns'),side=args.includes('--side');
const keyName=side?'side':columns?'columns':'callout';
const verify=(side?sideCases:columns?columnCases:calloutCases)(cases,data,[{op:'font',family:'EB Garamond'},'face'],[{op:'font',family:'Open Sans',weight:700},'title']);
const record={};
const samples=args.includes('--smoke')?1:1001;
for(const [host,lib] of [
  ['node',new SessionLibrary(require(resolve(addon)))],
  ['wasm',await SessionLibrary.fromWasm(await WebAssembly.compile(readFileSync(wasm)))]
]){
  const session=lib.session(), results=[];
  try {
    const run=i=>{
      const [{op,...fields},payload]=cases[keyName][i];
      const input=data[payload];
      return session.request(op,fields,typeof input==='string'?new TextEncoder().encode(input):input);
    };
    for(let i=0;i<4;i++) results.push(run(i));
    assert.equal(results[3].pages,1);
    const out=record[host]={};
    for(const [key,i] of Object.entries({fragment:4,caret:6,select:10,page:11,...side?{diagnostic:5,diagnostics:7}:legacy?{}:columns?{child:5,notices:7}:{line:5}})){
      const sample=run(i);
      if(legacy&&side){
        if(i===4) assert.equal(sample.lines[0].text,'Marée.');
        if(i===5) assert.equal(sample,null);
        if(i===6) assert.notEqual(sample,null);
        if(i===7) assert.deepEqual(sample,[]);
        if(i===10) assert(sample.length>0);
        if(i===11) assert.equal(sample.columns.length,1);
      }else if(legacy&&columns){
        if(i===4) assert.equal(sample.lines[0].text,'A.');
        if(i===6) assert.notEqual(sample,null);
        if(i===10) assert(sample.length>0);
      }else if(legacy){
        if(i===4) assert.deepEqual(sample.lines,[]);
        if(i===6) assert.equal(sample,null);
        if(i===10) assert.deepEqual(sample,[]);
      }
      const elapsed=[];
      for(let j=0;j<samples+25;j++){
        const start=performance.now();
        const current=run(i);
        const ms=performance.now()-start;
        if(j>=25) elapsed.push(ms);
        if(!j || j===samples+24) assert.deepEqual(current,sample);
      }
      elapsed.sort((a,b)=>a-b);
      out[key]={bytes:Buffer.byteLength(JSON.stringify(sample)),
        ms:[.5,.95,.99].map(q=>Number(elapsed[Math.ceil(samples*q)-1].toFixed(6)))};
    }
    if(!legacy){
      for(let i=4;i<cases[keyName].length;i++) results.push(run(i));
      verify({[keyName]:results});
    }
  }finally{session.close();}
}
console.log(JSON.stringify({samples,legacy,record},null,2));
