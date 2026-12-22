// Host observations for #2572. Use the actual display-list turn in
// addition to the logical VDT offset and measured line rectangle.
import {strict as assert} from 'node:assert';
import {createHash} from 'node:crypto';
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {createRequire} from 'node:module';
import {join} from 'node:path';
import {pathToFileURL} from 'node:url';

const root=new URL('../../../',import.meta.url);
const require=createRequire(new URL('packages/postext-cli/package.json',root));
const library=id=>import(pathToFileURL(require.resolve(id)).href);
const p=await library('postext'), fonts=await library('postext/shaping');
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
await fonts.measureWithFontFiles({});
const {faces}=JSON.parse(readFileSync(new URL('named-faces.json',import.meta.url)));
const families=['EB Garamond','Klee One','Zen Maru Gothic'];
const upright=process.argv.includes('--upright')?await import('./upright.mjs'):undefined;
const dash=upright||process.argv.includes('--dashes')?await import('./dash-rules.mjs'):undefined;
const selected=faces.filter(f=>((families.includes(f.family)||f.family==='Open Sans')&&f.weight!==500)
  ||(dash?.extra.includes(f.family)&&[400,700].includes(f.weight)));
if(dash)selected.push(dash.korean);
assert.equal(selected.length,dash?18:13);
const pdfDir=process.argv.indexOf('--pdf');
const data=new Map(), pdf=pdfDir>0?await library('postext-pdf'):undefined;
if(pdf)mkdirSync(process.argv[pdfDir+1]);
for(const f of selected){
  const file=f.origin==='cli'?new URL('packages/postext-cli/fonts/'+f.file,root):join(process.argv[2],f.file);
  const bytes=readFileSync(file);
  assert.equal(createHash('sha256').update(bytes).digest('hex'),f.sha256);
  data.set([f.family,f.weight,f.style].join(),Uint8Array.from(bytes));
  fonts.noteMeasuredFace(f.family,f.weight,f.style,bytes);
}

function project(doc){
  const text=[],ranges=[],boxes=[],baselines=[],origins=[];
  for(const block of doc.blocks)for(const l of block.lines){
    const b=l.bbox;
    text.push([block.pageIndex,l.text]);
    ranges.push([l.sourceStart,l.sourceEnd]);
    boxes.push([b.x,b.y,b.width,b.height]);
    baselines.push(l.baseline);
  }
  for(const [index,page] of p.documentDisplayList(doc).entries())for(const item of page.items){
    if(item.kind!=='text')continue;
    for(const l of item.lines)for(const r of l.runs){
      if(!r.text.includes('A'))continue;
      assert.ok(r.text.startsWith('A'),r.text);
      if(!item.rotate)origins.push([index,r.x,l.baseline,false]);
      else{
        assert.equal(item.rotate,90);
        const b=item.bbox, cx=b.x+b.width/2, cy=b.y+b.height/2;
        origins.push([index,cx-(l.baseline-cy),cy+(r.x-cx),true]);
      }
    }
  }
  assert.equal(origins.length,1);
  return {text,ranges,boxes,baselines,origins};
}

const pt=value=>({value,unit:'pt'});
const margins={top:pt(18),right:pt(18),bottom:pt(18),left:pt(18)};
const samples={latin:'ABC',bold:'**ABC**',emphasis:'*ABC*',mixed:'中ABC',heavy:'**中**ABC',
  first:'`echo` ABC',linked:'[`echo`](https://example.org/) ABC',after:'ABC `echo`'};
function* cases(){
  for(const [family,fontFamily] of families.entries()){
    for(const [mode,frame] of [['horizontal',false],['vertical',false],['frame',true]]){
      const vertical=mode!=='horizontal';
      for(const [size,height] of [[12,16],[11.5,23]])for(const [name,literal] of Object.entries(samples)){
        const key=[mode,family,height,name].join('-');
        const markdown=frame?'::::page{template=p}\n'+literal+'\n::::':literal;
        const config={locale:'en',layout:{layoutType:'single',...(vertical?{writingMode:'vertical-rl'}:{})},
          page:{width:pt(360),height:pt(364),dpi:72,margins},header:{elements:[]},footer:{elements:[]},
          bodyText:{fontFamily,fontSize:pt(size),lineHeight:pt(height),firstLineIndent:pt(0),
            textAlign:'left',snapToGrid:false,hyphenation:{enabled:false}},
          codeStyle:{fontFamily:'Open Sans',inline:{fontSize:pt(7.6),background:{model:'hex',hex:'#eceae4'},
            paddingX:pt(2),paddingY:pt(1),borderRadius:pt(1)}},
          ...(frame?{pageTemplates:[{id:'p',frames:[{name:'body',flow:true,width:pt(247),height:pt(179)}]}]}:{})};
        const measure=height===16&&['latin','heavy','first'].includes(name);
        yield {key,markdown,config,measure};
      }
    }
  }
}
for(const {key,markdown,config,measure} of dash?(upright??dash).cases(pt,margins,process.argv.includes('--companions')):cases()){
  const build=()=>p.buildDocument({markdown},config);
  const observed=project(build()),times=[];
  if(measure&&process.argv.includes('--measure'))for(let i=-5;i<101;i++){
    const start=performance.now(),doc=build(),ms=performance.now()-start;
    if(i>=0)times.push(ms);
    assert.deepEqual(project(doc),observed);
  }
  if(pdf){
    const bytes=await pdf.renderToPdf(build(),{date:new Date('2026-01-01T00:00:00Z'),accessible:true,
      fontProvider:async (family,w,slant)=>{
        const bytes=data.get([family,w,slant].join())??
          data.get([family,w>=600&&family==='Klee One'?600:400,'normal'].join());
        assert.ok(bytes,[family,w,slant].join());
        return bytes.slice();
      }});
    writeFileSync(join(process.argv[pdfDir+1],key+'.pdf'),Buffer.from(bytes),{flag:'wx'});
  }
  const marks=upright?undefined:dash?.marks(build());
  console.log(JSON.stringify({key,markdown,config,measure,observed,marks,times}));
}
