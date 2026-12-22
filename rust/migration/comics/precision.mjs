import {strict as assert} from 'node:assert';
import {readFileSync,writeFileSync} from "node:fs";
const xs=[];
for(const n of [6,8,72,96,128,168,240,360])for(let i=0;i<n;i++){
  const t=(i/n)*Math.PI*2;
  for(const a of [t,t*5+Math.PI/7,(t+Math.PI/2)*3]){
    xs.push([0,a,0],[1,a,0]);
    for(const power of [1,2/2.2,2/1.8,2/2.4,2/3.8,0.9])xs.push([2,Math.abs(Math.cos(a)),power]);
    xs.push([3,Math.sin(a)*210.5,Math.cos(a)*21.125]);
  }
}
for(let i=0;i<=90;i++){
  xs.push([2,4,i/90]);
  for(const e of [2.2,1.8,2.4,3.8])xs.push([2,0.99823/(1+i/90),e],[2,1-i/90,1/e]);
}
if(process.argv[2]==="prepare"){
  writeFileSync("input",xs.map(v=>v.join(' ')).join('\n')+'\n',{flag:'wx'});
}else{
  const {probe}=new WebAssembly.Instance(new WebAssembly.Module(readFileSync("target/wasm32-unknown-unknown/release/math.wasm"))).exports;
  const lines=readFileSync("output","utf8").trim().split('\n');
  assert.equal(lines.length,xs.length);
  const contours=process.argv.includes('--contours');
  const summary={};
  const differences=[];
  for(let i=0;i<xs.length;i++){
    const [mode,x,y]=xs[i];
    const expected=[Math.sin,Math.cos,Math.pow,Math.hypot][mode](x,y);
    const native=lines[i].split(' ').map(Number);
    for(const n of mode===3?[0,1,2]:contours?[0,1,3]:[0,1]){
      const key=['sin','cos','pow','hypot'][mode]+' '+['std','libm','scaled','contour'][n];
      const wasm=probe(n===2?8:n===3?mode+9:mode+4*n,x,y);
      const data=summary[key]??={samples:0,nativeVsWasm:0,nativeVsJS:0,wasmVsJS:0,maxDelta:0};
      if(n===3 && native[n]!==expected)differences.push({i,key,x,y,expected,actual:native[n]});
      data.samples++;
      data.nativeVsWasm+=+(native[n]!==wasm);
      data.nativeVsJS+=+(native[n]!==expected);
      data.wasmVsJS+=+(wasm!==expected);
      data.maxDelta=Math.max(data.maxDelta,Math.abs(native[n]-expected),Math.abs(wasm-expected));
    }
  }
  for(const key of ['sin libm','cos libm','pow libm','hypot scaled']){
    assert.equal(summary[key].nativeVsWasm,0,key);
  }
  if(contours){
    for(const key of ['sin contour','cos contour','pow contour'])assert.equal(summary[key].nativeVsWasm,0,key);
    summary.differences=differences;
  }
  console.log(JSON.stringify(summary,null,2));
}
