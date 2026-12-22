// Run in a fresh precision probe directory after building both targets.
import {strict as assert} from 'node:assert';
import {readFileSync,writeFileSync} from 'node:fs';

const angles=Array.from({length:120001},(_,i)=>((i-60000)/1000)*Math.PI/180);
if(process.argv[2]==='prepare'){
  writeFileSync("skew-input",angles.map(x=>'12 '+x+' 0\n').join(''),{flag:'wx'});
}else{
  const module=new WebAssembly.Module(readFileSync('target/wasm32-unknown-unknown/release/math.wasm'));
  assert.deepEqual(WebAssembly.Module.imports(module),[]);
  const {probe}=new WebAssembly.Instance(module).exports;
  const lines=readFileSync('skew-output','utf8').trim().split('\n');
  assert.equal(angles.length,lines.length);
  const stats={angles:angles.length,nativeVsJS:0,wasmVsJS:0,nativeVsWasm:0,stdVsJS:0,pxfmVsJS:0};
  for(let i=0;i<angles.length;i++){
    const angle=angles[i];
    const expected=Math.tan(angle);
    const [rust,std,pxfm]=lines[i].split(' ').map(Number);
    const wasm=probe(12,angle,0);
    stats.nativeVsJS+=+(rust!==expected);
    stats.wasmVsJS+=+(wasm!==expected);
    stats.nativeVsWasm+=+(wasm!==rust);
    stats.stdVsJS+=+(std!==expected);
    stats.pxfmVsJS+=+(pxfm!==expected);
  }
  console.log(JSON.stringify(stats,null,2));
  for(const key of ['nativeVsJS','wasmVsJS','nativeVsWasm'])assert.equal(stats[key],0,key);
}
