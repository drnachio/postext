// Publicly exported number series, as seen by both original bridges.
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
import assert from 'node:assert/strict';
const require = createRequire(new URL('../../packages/postext-cli/package.json',import.meta.url));
const p=await import(pathToFileURL(require.resolve('postext')).href);
const host=p.activeEngineKind();
assert.equal(host,process.env.POSTEXT_ENGINE);
const formats=[...new Set(['decimal','decimal-02','lower-roman','upper-roman','lower-alpha','upper-alpha',
  ...p.EAST_ASIAN_NUMERAL_STYLES,...p.ARABIC_NUMERAL_STYLES,...p.CYRILLIC_NUMERAL_STYLES])];
const inputs=[-1,0,1,2,3,4,5,8,9,10,11,12,13,16,19,20,21,24,25,26,27,28,29,30,31,32,33,35,36,37,44,45,46,47,48,49,50,51,59,80,99,100,101,110,111,203,305,400,700,888,999,1000,1010,2026,3999,4000,9999,10000,10001,10300,11000,15000,100000,100001,100010001,1000001000011];
function pass(){
  return formats.map(style=>inputs.map(n=>n>15000&&style.includes("roman")?null:p.formatNumeral(n,style)));
}
const times=[];
let values;
for(let i=0;i<111;++i){
  const at=performance.now();
  values=pass();
  if(i>=10)times.push(performance.now()-at);
}
times.sort((a,b)=>a-b);
process.stdout.write(JSON.stringify({version:p.POSTEXT_VERSION,inputs,formats,values,
  timing:{host,trials:times.length,p50:times[50],p95:times[95],p99:times[99]}}));
