// Pin 1.x slot order and text independently of the Rust page classification.
import {strict as assert} from 'node:assert';
import {readFileSync,writeFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
import {digest,quantiles} from './reflow-inputs.mjs';

const require=createRequire(new URL('../../../packages/postext-cli/package.json',import.meta.url));
const p=await import(pathToFileURL(require.resolve('postext')));
const shape=await import(pathToFileURL(require.resolve('postext/shaping')));
const host=p.activeEngineKind();
assert.equal(host,process.env.POSTEXT_ENGINE);
const [destination,inputs]=process.argv.slice(2);
assert.ok(inputs&&destination,'supply a fresh output and input path');
const missing=new Set();
await shape.measureWithFontFiles({onUnmeasuredFont:f=>missing.add(f)});
for(const weight of [400,600,700]){
  const face=readFileSync(new URL('../../../packages/postext-cli/fonts/OpenSans-'+weight+'.ttf',import.meta.url));
  for(const name of ['Open Sans','EB Garamond'])shape.noteMeasuredFace(name,weight,'normal',face);
}

const pt=value=>({value,unit:'pt'});
const roles=['all','body','opener','part','blank','composed','comic','plate'];
const mark=(id,page,side,top)=>({
  id,kind:'text',content:id+' {pageNumber}',fontFamily:'Open Sans',fontWeight:400,
  fontSize:pt(8),placement:{anchor:{to:'container',edge:top?'top-left':'bottom-left'}},
  ...page?{pages:page}:{},...side?{parity:side}:{},
});
function slot(prefix,top){
  return {elements:[mark(prefix+'X',null,null,top),
    ...roles.map((role,i)=>mark(prefix+i,role,null,top)),
    mark(prefix+'O','body','odd',top),mark(prefix+'E','body','even',top)]};
}
const base={
  locale:'en',page:{dpi:72,width:pt(300),height:pt(240),
    margins:{top:pt(25),left:pt(20),bottom:pt(26),right:pt(20)}},
  layout:{layoutType:'single'},
  bodyText:{fontFamily:'Open Sans',fontSize:pt(10),lineHeight:pt(13),textAlign:'left',hyphenation:{enabled:false}},
  header:slot('H',true),footer:slot('F',false),
};
const br=':::pagebreak';
const fixed='::::page{template=p}\n:::frame{slot=text}\nInside.\n:::\n::::';
const part=':::part{number="III" title="Islands"}\n:::';
const items=[];
const add=(key,parts,config={})=>items.push({key,markdown:parts.join('\n\n'),config:{...base,...config}});
add('empty',[]);
add('empty-separator',[br,'After.']);
add('end-break',['A.',br]);
add('blank-middle',['A.',br,br,'After.']);
add('two-sides',['One.',br,'Two.',br,'Three.']);
add('opening',['# Cape','Water.',br,'Port.']);
add('later-heading',['Day.','## Afternoon','Evening.']);
add('new-chapter',['# Cape','Sea.','# River','Lake.']);
add('part',[part,'Text.']);
add('later-part',['Text.',part,'New.']);
add('forced-blank',['First.','# Second','Text.']);
add('named',['# Cape {style=blue}','Text.',br,'Another.'],{
  headingStyles:[{id:'blue',numbered:false,header:slot('N',true)}]});
add('hidden',['# Cape {style=blue}',br,'Another.'],{
  headingStyles:[{id:'blue',numbered:false,hidden:true,footer:slot('N',false)}]});
for(const span of ['page','column']){
  for(const enabled of [false,true]){
    const h={fontFamily:'Open Sans',levels:[{level:2,span,numbered:false,breakBefore:{enabled,parity:'any'}}]};
    add('level-'+span+'-'+enabled,['## Island','Before.',br,'After.'],{headings:h});
    add('named-'+span+'-'+enabled,['## Island {style=local}','Before.',br,'After.'],{
      headings:h,headingStyles:[{id:'local',span:span==='column'?'page':'column',
        numbered:false,breakBefore:{enabled:!enabled,parity:'any'},header:slot('L',true)}]});
  }
}
for(const role of ['composed','body','opener','blank','part','comic','plate','cover']){
  const t={id:'p',role,frames:[{name:'text',width:pt(160),height:pt(80)}]};
  add('fixed-'+role,[fixed,fixed],{pageTemplates:[t]});
  add('own-'+role,[fixed,'Outside.'],{pageTemplates:[{...t,header:slot('T',true),footer:false}]});
}
add('no-odd-head',['Text.',br,'Other.'],{header:{elements:[{...mark('Q','opener','odd',true)},
  {...mark('B','blank','even',true)}]}});
add('legacy-key',['Text.',br,'Other.'],{header:{elements:[{...mark('R',null,null,true),hideOnFirstPage:true}]}});
assert.equal(new Set(items.map(t=>t.key)).size,items.length);
function view(doc){
  return doc.pages.map(page=>{
    const texts=k=>(page[k]?.blocks??[]).filter(b=>b.kind==='text').map(b=>b.lines.map(l=>l.text).join(''));
    return [page.composed?.role??page.role,page.pageLabel,texts('header'),texts('footer')];
  });
}
const data={engine:host,version:p.POSTEXT_VERSION,node:process.version,warmups:2,samples:11,unit:'ms',
  percentiles:[50,95,99],input:digest(items),rows:[]};
for(const {key,markdown,config} of items){
  const times=[];
  let pages;
  for(let i=0;i<data.samples+data.warmups;i++){
    const t=performance.now(),doc=p.buildDocument({markdown},config),elapsed=performance.now()-t;
    const here=view(doc);
    if(i===0)pages=here;
    else assert.deepEqual(here,pages,key);
    if(i>=data.warmups)times.push(elapsed);
  }
  data.rows.push({key,pages,compose:quantiles(times)});
}
assert.deepEqual([...missing],[]);
writeFileSync(inputs,JSON.stringify(items)+'\n',{flag:'wx'});
writeFileSync(destination,JSON.stringify(data,null,2)+'\n',{flag:'wx'});
console.log(host,items.length,data.rows.reduce((n,r)=>n+r.pages.length,0),data.input);
