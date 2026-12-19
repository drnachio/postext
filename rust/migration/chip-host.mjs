// Fields and chips are structural inline objects. Use the same face and
// dimensions as the archival controls to isolate the VDT from PDF painting.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
const require=createRequire(new URL('../../packages/postext-cli/package.json',import.meta.url));
const load=id=>import(pathToFileURL(require.resolve(id)).href);
const p=await load('postext'),shaping=await load('postext/shaping');
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
const missing=new Set();
await shaping.measureWithFontFiles({onUnmeasuredFont:f=>missing.add(f)});
const face=new Uint8Array(readFileSync(new URL('../../apps/web/public/fonts/Lora-Regular.ttf',import.meta.url)));
for(const family of ['Lora','EB Garamond','Open Sans']){
  for(const weight of [400,600,700])for(const style of ['normal','italic'])
    shaping.noteMeasuredFace(family,weight,style,face);
}
const pt=value=>({value,unit:'pt'});
const px=n=>Math.round(n*100);
const field={id:'field',backgroundEnabled:false,borderColor:{hex:'#999999',model:'hex'},
  borderWidth:pt(0.5),borderRadius:pt(0),minWidth:pt(60)};
const badge={id:'badge',backgroundEnabled:true,background:{model:'hex',hex:'#eeeebb'},paddingX:pt(6),
  paddingY:pt(1),marginLeft:pt(2),marginRight:pt(3),borderRadius:pt(4),fontSize:pt(9)};
const empty=':chip[ ]{style="field" field="a" kind="number"}';
const a=':chip[Badge]{style="badge"}';
const cases=[
  ['fields','Total :chip[ ]{style="field" field="total" format="currency" calc="sum(a, b)"} '+empty+' '+empty.replace('field="a"','field="b"')],
  ['line','Answer '+empty+' then go to the following instructions.'],
  ['words','Before :chip[example] after.'],
  ['accent','Luz :chip[jardín] y :chip[líneas].'],
  ['fallback','Hey :chip[Label]{style="unknown"} and :chip[Test].'],
  ['badge','Read '+a+' here.'],
  ['adjacent',a+a+' '+a],
  ['wrap',Array(9).fill('Answer '+empty).join(' ')],
  ['wrap2',Array(9).fill('Read '+a+' then go to the next chapter.').join(' ')],
  ['styles','One '+a+' two '+empty+'.'],
  ['default','A :chip[test] and :chip[one more] here.',[]],
  ['required',':chip[ ]{field="q" required="true"}'],
  ['long',':chip[The weather in the valley] and answers.'],
];
const times={};
for(const [id,markdown,chipStyles=[field,badge]] of cases){
  const c={page:{width:pt(300),height:pt(400),margins:{top:pt(24),bottom:pt(24),left:pt(24),right:pt(24)}},
    locale:'en-us',layout:{layoutType:'single'},chipStyles};
  const compose=()=>p.buildDocument({markdown},c);
  const doc=compose();
  const lines=doc.blocks.flatMap(b=>b.lines.map(l=>[l.text,px(l.bbox.x),px(l.bbox.y),px(l.bbox.width),px(l.baseline),
    l.segments?.filter(s=>s.chip).map(({width,chip:q})=>[q.styleId,q.runs.map(r=>r.text).join(''),px(width),px(q.boxWidth),px(q.ascent),px(q.descent),px(q.paddingX),px(q.borderWidth),px(q.borderRadius),q.field?.name??null])??[]]));
  console.log(JSON.stringify({id,markdown,config:c,lines}));
  if(process.argv.includes('--bench')&&['fields','wrap','wrap2'].includes(id)){
    const samples=[];
    for(let i=0;i<101;i++){
      const start=performance.now();
      const test=compose();
      samples.push(+(performance.now()-start).toFixed(6));
      assert.equal(test.pages.length,doc.pages.length);
    }
    times[id]=samples;
  }
}
assert.deepEqual([...missing],[]);
console.error(JSON.stringify({engine:p.activeEngineKind(),version:p.POSTEXT_VERSION,times}));
