// Reproduce the archival matrix in postext-pdf's pdfaConformance test
// through the installed entry points. Use a single local font file, one
// explicit date and the real offline shaping host for both engines.
import assert from 'node:assert/strict';
import {vectors} from './pdf-vector.mjs';
import {production} from './pdf-print.mjs';
import {equations} from './pdf-equations.mjs';
import {extra} from './pdf-extra.mjs';
import {readFileSync,mkdirSync,writeFileSync} from 'node:fs';
import {join,resolve} from 'node:path';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
const require=createRequire(new URL('../../packages/postext-cli/package.json',import.meta.url));
const load=id=>import(pathToFileURL(require.resolve(id)).href);
const p=await load('postext'),shaping=await load('postext/shaping'),pdf=await load('postext-pdf');
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
const read=name=>new Uint8Array(readFileSync(new URL('../../'+name,import.meta.url)));
const font=read('apps/web/public/fonts/Lora-Regular.ttf');
const profile=read('apps/web/public/icc/fogra39.icc');
const out=resolve(process.argv[2]);
mkdirSync(out);
const write=(name,bytes)=>writeFileSync(join(out,name),bytes,{flag:'wx'});
const missing=new Set();
await shaping.measureWithFontFiles({onUnmeasuredFont:f=>missing.add(f)});
for(const family of ['Lora','EB Garamond','Open Sans']){
  for(const weight of [400,600,700])for(const style of ['normal','italic'])
    shaping.noteMeasuredFace(family,weight,style,font);
}
const pt=value=>({value,unit:'pt'});
const base={page:{width:pt(300),height:pt(400),margins:{top:pt(24),bottom:pt(24),left:pt(24),right:pt(24)}},
  locale:'en-us',layout:{layoutType:'single'},
  chipStyles:[{id:'field',backgroundEnabled:false,borderColor:{hex:'#999999',model:'hex'},
    borderWidth:pt(0.5),borderRadius:pt(0),minWidth:pt(60)}]};
const markdown=[
  '# Leaf pigments',
  'Shade leaves hold more chlorophyll. See [the method](#method) and [a site](https://example.org).',
  '## Method {#method}',
  '- one\n- two',
  'Total :chip[ ]{style="field" field="total" format="currency" calc="sum(a, b)"} :chip[ ]{style="field" field="a" kind="number"} :chip[ ]{style="field" field="b" kind="number"}',
].join('\n\n');
const metadata={title:'Leaf pigments',author:'Ana Ruiz and Li Wei',description:'A test thesis',keywords:'chlorophyll, light',
  identifier:'doi:10.1234/abc',rights:'CC BY 4.0',publisher:'Test University'};
const article={title:'Leaf pigments',article:{
  journal:{title:'Journal of Leaves & Light',abbrev:'J Leaves',issn:{print:'0317-8471',electronic:'2049-3630'},publisher:'Test University Press'},
  volume:12,issue:3,fpage:181,lpage:190,doi:'10.5555/leaves.2026.012',license:'CC-BY-4.0',
  keywords:['chlorophyll','light'],abstract:'Shade leaves hold more chlorophyll.',
  authors:[{name:'Ana Ruiz',orcid:'0000-0002-1825-0097'},{name:{given:'Wei',family:'Li'}}]}};
const file=attach=>({archive:{attach}}), no={accessible:false}, both=file(['source','config']), src=file(['source']);
const modes=[
  ['1b',no],['1a'],['2b',no],['2u ua1'],['2a ua1'],['3u',both],['3a ua1',src],['4',no],['4'],
  ['4f',{...no,...src}],['4 ua2'],['4f ua2',both],['2b ua1',{},'press'],
  ['2b',no,'article'],['3u ua1',{},'article'],['4',{},'article'],['4 ua2',{},'article'],
  ['3b',both],['ua1'],['ua2'],['',{}],['',no],['2u',{},'plain'],
];
const cases=[],times=[];
const vector=process.argv.includes('--vector');
const printing=process.argv.includes('--print');
const extended=process.argv.includes('--extended');
const math=process.argv.includes('--equations');
if(math)await p.initMathEngine();
const date='2026-12-12T10:00:00Z';
for(const [i,[group,settings={},variant='',options]] of (math?equations:vector?vectors:printing?production:extended?extra:modes).entries()){
  const flavours=group.split(' ').filter(Boolean);
  const conformance=flavours.map(f=>f.startsWith('ua')?'pdfua-'+f.slice(2):'pdfa-'+f);
  const config={...base,pdfGeneration:{...settings,conformance}};
  if(math&&variant.math)config.math=variant.math;
  if(printing){
    Object.assign(config,variant);
    config.page={...base.page,...variant.page};
  }
  if(variant==='press')config.print={standard:'pdfx4',outputProfile:'fogra39'};
  const meta=variant==='article'?article:metadata;
  const raw=math?variant.markdown:vector?Array.from({length:variant.copies},(_,n)=>'![Plate '+(n+1)+'](map.svg)').join('\n\n:::pagebreak\n\n'):printing?'# Spring\n\nField guide to leaves. [Read](https://example.net).\n\n## Method\n\nA shaded leaf.':extended?variant:variant==='plain'?'First paragraph. Test of an office ligature, accents and punctuation.\n\nAnother line about the light in Málaga.':markdown;
  const id=math?(i+90)+'-'+variant.name:vector?(i+71)+'-'+variant.name:String(i+(printing?51:extended?31:1)).padStart(2,'0')+'-'+(group.replaceAll(' ','-')||'default');
  const spec={id,flavours,date,config,metadata:meta,markdown:raw,...(options?{options}:{})};
  if(vector)spec.svg=variant.svg;
  const warnings=[];
  const opts={...options,fontProvider:async()=>font.slice(),date:new Date(date),onWarning:w=>warnings.push(w.kind),
    ...(config.print?{outputProfile:profile}:{}),archiveSources:{markdown:[{name:'thesis.md',text:raw}],config}};
  const resources=vector?[{id:'map',kind:'svg',typeId:'figure',createdAt:0,updatedAt:0,
    svg:{fileId:'map.svg',width:200,height:100}}]:undefined;
  if(vector)opts.resourceBytes=id=>id==='map.svg'?new TextEncoder().encode(variant.svg):undefined;
  const t=performance.now();
  const doc=p.buildDocument({markdown:raw,metadata:meta,resources},config);
  if(vector)assert.equal(doc.pages.length,variant.copies);
  const mid=performance.now();
  const bytes=await pdf.renderToPdf(doc,opts);
  const end=performance.now();
  write(id+'.pdf',bytes);
  cases.push(spec);
  const record={id,pages:doc.pages.length,size:bytes.length,warnings,layout:mid-t,publish:end-mid};
  if(process.argv.includes('--bench')&&(math?[0]:vector?[0,5,19]:printing?[1,5,9,12]:extended?[3,5]:[3,11,12,22]).includes(i)){
    record.samples=[];
    for(let n=0;n<101;n++){
      const start=performance.now();
      const generated=await pdf.renderToPdf(doc,{...opts,onWarning:()=>{}});
      record.samples.push(+(performance.now()-start).toFixed(6));
      assert.equal(generated.length,bytes.length);
    }
  }
  times.push(record);
}
write('cases.ndjson',cases.map(v=>JSON.stringify(v)).join('\n')+'\n');
console.log(JSON.stringify({version:p.POSTEXT_VERSION,engine:p.activeEngineKind(),node:process.version,
  missing:[...missing],times,peakKiB:process.resourceUsage().maxRSS}));
