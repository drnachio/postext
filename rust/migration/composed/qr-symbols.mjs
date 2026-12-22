// Public byte-mode symbols at both boundaries of every version and strength.
// Read the existing Postext tables solely to choose input lengths.
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
import {quantiles} from './reflow-inputs.mjs';

const src=readFileSync(new URL('../../../packages/postext/src/video/qr.ts',import.meta.url),'utf8');
function table(name){
  const literal=src.split('const '+name+': number[][] = ')[1].split(';')[0];
  return JSON.parse(literal.replace(/,\s*\]/g,']'));
}
const ecc=table('ECC_CODEWORDS_PER_BLOCK'),blocks=table('NUM_ERROR_CORRECTION_BLOCKS');
function length(v,level){
  let modules=(16*v+128)*v+64;
  if(v>=2){
    const n=Math.floor(v/7)+2;
    modules-=(25*n-10)*n-55;
    if(v>=7)modules-=36;
  }
  return Math.floor(modules/8)-blocks[level][v]*ecc[level][v]-(v<=9?2:3);
}
const rows=[];
for(const [level,ecl]of [...'LMQH'].entries()){
  let last=0;
  for(let v=1;v<=40;v++){
    const end=length(v,level);
    for(const n of [last+1,end]){
      const text=Array.from({length:n},(_,i)=>String.fromCodePoint(33+(i*31+n*17+level)%94)).join('');
      rows.push({key:ecl+'-'+v+'-'+n,ecl,text,size:v*4+17});
    }
    last=end;
  }
  rows.push({key:ecl+'-overflow',ecl,text:'a'.repeat(last+1),size:0});
  for(const [i,text] of ['', '中🌅café', 'https://example.org/a?ref=123', '1'.repeat(50), 'a\u0000b\nc'].entries())
    rows.push({key:ecl+'-sample-'+i,ecl,text});
}
if(process.argv.includes('--inputs')){
  for(const row of rows)console.log(JSON.stringify(row));
}else{
  const require=createRequire(new URL('../../../packages/postext-cli/package.json',import.meta.url));
  const p=await import(pathToFileURL(require.resolve('postext')));
  const host=p.activeEngineKind();
  assert.equal(host,process.env.POSTEXT_ENGINE);
  for(const row of rows){
    const {key,text,ecl}=row;
    const start=performance.now(),matrix=p.encodeQr(text,ecl)??null,cold=performance.now()-start;
    if(row.size!==undefined)assert.equal(matrix?.size??0,row.size,key);
    const times=[];
    for(let i=-5;i<101;i++){
      const now=performance.now(),result=p.encodeQr(text,ecl)??null;
      const elapsed=performance.now()-now;
      if(i>=0)times.push(elapsed);
      assert.equal(result?.size,matrix?.size);
    }
    console.log(JSON.stringify({key,host,cold,ms:quantiles(times),matrix}));
  }
}
