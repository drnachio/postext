// Public 1.x writer and reader. A host choice selects layout kernels.
// The structural codec in these controls is still TypeScript.
import {strict as assert} from 'node:assert';
import {createHash} from 'node:crypto';
import {mkdirSync, readFileSync, writeFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {join} from 'node:path';
import {pathToFileURL} from 'node:url';
const require=createRequire(new URL('../../packages/postext-cli/package.json',import.meta.url));
const load=name=>import(pathToFileURL(require.resolve(name)).href);
const [dir,...flags]=process.argv.slice(2);
if(!dir)throw Error('Usage: compact-host.mjs NEW-DIRECTORY [--smoke] [--baseline]');
mkdirSync(dir);
const backend=process.env.POSTEXT_ENGINE;
const smoke=flags.includes('--smoke');
const baseline=flags.includes('--baseline');
const hash=data=>createHash('sha256').update(data).digest('hex');
const start=performance.now();
const p=await load('postext');
const shaping=await load('postext/shaping');
assert.ok(['native','wasm'].includes(backend));
assert.equal(p.activeEngineKind(),backend,'missing requested engine');
const missing=new Set();
await shaping.measureWithFontFiles({onUnmeasuredFont:f=>missing.add(f)});
const fonts={};
for(const [family,prefix] of [['EB Garamond','EBGaramond'],['Open Sans','OpenSans']]){
  for(const name of ['400','400i','700','700i',...(prefix==='OpenSans'?['600']:[])]){
    const file=prefix+'-'+name+'.ttf';
    const bytes=readFileSync(new URL('../../packages/postext-cli/fonts/'+file,import.meta.url));
    fonts[file]=hash(bytes);
    shaping.noteMeasuredFace(family,parseInt(name),name.endsWith('i')?'italic':'normal',bytes);
  }
}
await p.initMathEngine();
const initMs=performance.now()-start;
const config={layout:{layoutType:'single'},bodyText:{fontFamily:'EB Garamond',hyphenation:{enabled:false}}};
const build=(markdown,settings=config)=>p.buildDocument({markdown},settings);
const fixtures={};
const run=(id,doc,iterations)=>{
  const samples={};
  function measure(op,fn) {
    const t=performance.now(),out=fn();
    (samples[op]??=[]).push(+(performance.now()-t).toFixed(6));
    return out;
  }
  let frame,decoded;
  for(let i=0;i<iterations;i++){
    frame=measure('encode',()=>p.encodeCompactVdt(doc));
    assert.equal(measure('verify',()=>p.verifyCompactVdt(frame)),true);
    decoded=measure('decode',()=>p.decodeCompactVdt(frame));
  }
  const memory=process.memoryUsage().rss;
  const info=p.inspectCompactVdt(frame);
  assert.equal(info.valid,true);
  assert.equal(info.version,1);
  assert.equal(info.byteLength,frame.byteLength);
  const check=p.encodeCompactVdt(decoded);
  const byteStable=hash(frame)===hash(check);
  if(!baseline||id!=='edge')assert.ok(byteStable,id+' re-encode mismatch');
  if(id!=='edge'||!baseline)assert.deepEqual(decoded,doc,id+' values');
  writeFileSync(join(dir,id+'.pvdt'),frame);
  fixtures[id]={pages:doc.pages.length,blocks:doc.blocks.length,...info,sha256:hash(frame),byteStable,memory,samples};
  console.error(backend,id,doc.pages.length,frame.length,hash(frame).slice(0,12));
};
const repeats=smoke?2:101;
const normal=build('Résumé 🌿. A *word* and a **second** word.\n\nA [link](https://example.org).');
const edge={...normal,_wire:{
  text:'\ufeffTitle',empty:'',nul:'a\0b',multilingual:'東京 العربية e\u0301 🦉',absent:undefined,nothing:null,
  ['\ufeffkey']:'leading character',['__proto__']:'own property',bytes:new Uint8Array([0,1,127,128,255]),
  positive:true,negative:false,numbers:[-0,1.25,NaN,Infinity,-Infinity,Number.MIN_VALUE,Number.MAX_VALUE],
  bounds:{x:-0,y:8,width:2**40,height:Math.PI},reordered:{width:1,height:2,y:3,x:4},
  delta:[0,1,2,-2147483648,2147483647,-1,0,999999],second:[-1,-1,0,10],
  sparse:[-0,0,0,0],small:[-1073741824,1073741823],outside:[-1073741825,1073741824],
  ordered:{'255':'z','3':'x','2':'y','00':'d','0':'e','4294967295':'last'},
}};
run('edge',edge,repeats);
const input=Buffer.from(readFileSync(join(dir,'edge.pvdt')));
const result=p.decodeCompactVdt(input)._wire;
const findings={title:result.text===edge._wire.text,key:Object.hasOwn(result,'\ufeffkey'),
  property:Object.hasOwn(result,'__proto__')&&result.__proto__==='own property',
  independent:result.bytes.buffer!==input.buffer&&result.bytes.constructor===Uint8Array};
if(!baseline)assert.ok(Object.values(findings).every(Boolean),JSON.stringify(findings));
run('rich',build('# One\n\n'+('An *emphasized* word in an **edited** paragraph. ').repeat(65)
  +'\n\n:::pagebreak\n\n## Two\n\nA reference[^a].\n\n[^a]: A footnote.'),repeats);
run('science',build('# Physics\n\nInline $E=mc^2$.\n\n$$F=G\\frac{m_1 m_2}{r^2}$$\n\n:::callout{title="Key Law"}\nForce scales inversely with squared distance.\n:::\n\n| Item | Cost |\n| :--- | ---: |\n| Tea | 12 |'),repeats);
run('arabic',build('# حكاية التاجر\n\nبلغني أيها الملك السعيد ذو الرأي الرشيد أن تاجراً من التجار كان كثير المال.\n\n:::verse\nأَشْرَقَتْ فِي الدُّجَى || من نُورِهَا\n:::',{...config,direction:'rtl',locale:'ar'}),repeats);
run('vertical',build('# 第一章\n\n{私|わたくし}はその人を常に先生と呼んでいた。',{...config,locale:'ja',layout:{writingMode:'vertical-rl'}}),repeats);
for(const n of smoke?[10]:[100,500,1000,5000]){
  const source=Array.from({length:n},(_,i)=>
    'Page '+(i+1)+'. The text of a short paragraph, measured from the supplied font.\n\nOne word changes here.'
  ).join('\n\n:::pagebreak\n\n');
  const doc=build(source);
  assert.equal(doc.pages.length,n);
  run('pages-'+n,doc,repeats);
}
console.log(JSON.stringify({version:p.POSTEXT_VERSION,backend,node:process.version,fonts,initMs,
  peakKiB:process.resourceUsage().maxRSS,findings,unmeasured:[...missing],fixtures}));
