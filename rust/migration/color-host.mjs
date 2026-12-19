// Compare the public ICC profile and output transform APIs. The original
// profile bytes come from the Postext distribution, never a system directory.
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
const require = createRequire(new URL('../../packages/postext-cli/package.json', import.meta.url));
const p = await import(pathToFileURL(require.resolve('postext')).href);
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
const benchmark=process.argv.includes('--bench');
const data=process.argv.includes('--write-resources');
const srgbUrl=new URL('../crates/engine/data/srgb.icc',import.meta.url);
const tableUrl=new URL('../crates/engine/data/press.json',import.meta.url);
if(data){
  writeFileSync(srgbUrl,p.srgbProfileBytes());
  writeFileSync(tableUrl,JSON.stringify(p.OUTPUT_PROFILES,null,2)+'\n');
}
assert.deepEqual([...readFileSync(srgbUrl)],[...p.srgbProfileBytes()]);
assert.deepEqual(JSON.parse(readFileSync(tableUrl,'utf8')),p.OUTPUT_PROFILES);
const intents=['relative','perceptual','saturation','absolute'];
const samples=[[0,0,0],[1,1,1],[.5,.5,.5],[.23,.23,.23],[1,0,0],[0,1,0],[0,0,1],[0,1,1],[1,0,1],[1,1,0]];
for(let i=0;i<96;i++)samples.push([(i*79+41)%256/255,(i*151+71)%256/255,(i*97+227)%256/255]);
const xyz=v=>[v.X,v.Y,v.Z],lab=v=>[v.L,v.a,v.b],cmyk=v=>[v.c,v.m,v.y,v.k];
const profiles=[['srgb',p.srgbProfileBytes()],...p.OUTPUT_PROFILES.map(({id})=>[id,readFileSync(new URL('../../packages/postext/icc/'+id+'.icc',import.meta.url))])];
const stats=[];
let sink=0;
function time(fn){
  for(let i=0;i<5;i++)sink+=fn();
  const t=[];
  for(let i=0;i<101;i++){const start=performance.now();const value=fn();t.push(performance.now()-start);sink+=value;}
  t.sort((a,b)=>a-b);
  return {p50:t[50],p95:t[95],p99:t[99]};
}
for(const [id,bytes] of profiles){
  const profile=p.parseIccProfile(bytes);
  const {version,hash,description,copyright,deviceClass,colorSpace,pcs,mediaWhite,mediaBlack}=profile;
  const meta={id,version,hash,description,copyright,deviceClass,colorSpace,pcs,white:xyz(mediaWhite),black:mediaBlack?xyz(mediaBlack):null};
  if(benchmark){
    const parse=time(()=>p.parseIccProfile(bytes).version);
    const xyz=p.deviceToXyz(profile);
    const input=time(()=>{let s=0;for(const rgb of samples)s+=xyz([...rgb,.13]).Y;return s;});
    if(id==='srgb'){stats.push({id,parse,input});continue;}
    const tr=p.outputTransform(profile);
    const process=time(()=>{let s=0;for(const rgb of samples){const c=tr.fromRgb(...rgb);s+=tr.proof(c,true)[0]+c.k;}return s;});
    stats.push({id,parse,input,process});
    continue;
  }
  if(process.argv.includes('--pixels')){
    if(id==='srgb')continue;
    const o=p.outputTransform(profile);
    const rgba=Uint8Array.from({length:1024},(_,i)=>(i*31+Math.floor(i/4)*47)%256);
    const lut=p.buildRgbLut(17,4,(r,g,b)=>cmyk(o.fromRgb(r,g,b)));
    const soft=p.buildRgbLut(17,3,(r,g,b)=>o.proof(o.fromRgb(r,g,b),true));
    const pixels=useWasm=>{
      p.useWasmColorLut(useWasm);
      const {cmyk:inks,alpha}=p.separateRgbaLut(lut,rgba,false);
      return {id,inks:[...inks],alpha:[...alpha],flat:[...p.separateRgbaLut(lut,rgba,true).cmyk],
        proof:[...p.proofRgbaLut(soft,rgba)]};
    };
    const result=pixels(false);
    assert.deepEqual(result,pixels(true));
    console.log(JSON.stringify(result));
    continue;
  }
  const sets=[];
  for(const intent of intents) {
    const device=p.deviceToXyz(profile,intent);
    if(id==='srgb'){
      sets.push({intent,values:samples.map(rgb=>[rgb,xyz(device(rgb)),lab(p.srgbToLab(...rgb)),p.labToSrgb(p.srgbToLab(...rgb))])});
      continue;
    }
    for(const [blackPointCompensation,preserveNeutrals] of [[true,true],[false,false]]){
      const o=p.outputTransform(profile,{intent,blackPointCompensation,preserveNeutrals});
      sets.push({intent,blackPointCompensation,preserveNeutrals,blackPoint:lab(o.blackPoint),values:samples.map(rgb=>{
        const sep=o.fromRgb(...rgb),relative=o.toLab(sep),paper=o.toLab(sep,true);
        const dst=xyz(device([...rgb,.13]));
        return [rgb,cmyk(sep),lab(relative),lab(paper),o.proof(sep),o.proof(sep,true),dst,
          cmyk(o.fromXyz({X:dst[0],Y:dst[1],Z:dst[2]})),lab(p.cmykToLab(profile,sep,intent)),
          cmyk(p.labToCmyk(profile,relative,intent)),p.totalAreaCoverage(sep)];
      })});
    }
  }
  console.log(JSON.stringify({meta,sets}));
}
if(benchmark){
  assert(Number.isFinite(sink));
  console.log(JSON.stringify({version:p.POSTEXT_VERSION,engine:p.activeEngineKind(),unit:'ms',node:process.version,n:101,warmup:5,colors:samples.length,stats},null,2));
}
