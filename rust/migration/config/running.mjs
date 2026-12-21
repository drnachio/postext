// Time the original publication hosts with exact, offline font coverage.
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {join,resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
const root=new URL('../../../',import.meta.url);
const require=createRequire(new URL('packages/postext-cli/package.json',root));
const library=id=>import(pathToFileURL(require.resolve(id)).href);
const p=await library('postext'),fonts=await library('postext/shaping');
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
await fonts.measureWithFontFiles({});
const roman='Open Sans',noto='Noto Sans KR';
function face(family,weight,path){
  const bytes=readFileSync(path);
  fonts.noteMeasuredFace(family,weight,'normal',bytes);
  assert.ok(p.registerFontCoverage(family,weight,'normal',bytes));
}
for(const weight of [400,600,700])face(roman,weight,new URL('packages/postext-cli/fonts/OpenSans-'+weight+'.ttf',root));
for(const weight of [400,700])face(noto,weight,join(resolve(process.argv[2]),weight+'-normal.ttf'));
const slot=(kind,fontFamily,content,parity='all')=>({[kind]:{elements:[{
  id:'mark',kind:'text',content,fontFamily,fontWeight:fontFamily===noto?700:600,fontSize:{value:8,unit:'pt'},parity,
  placement:{anchor:{to:'container',edge:kind==='header'?'bottom-left':'top-left'},
    offset:{y:{unit:'pt',value:kind==='header'?-16:16}},size:{width:'auto',height:'auto'}},
}]}});
const text='첫 번째 장',end='End.',normal='# '+text+'\n\n책.\n\n:::pagebreak\n\n'+end;
const results=[];
function test(name,locale,markdown,settings={},measure=false){
  const family=locale==='en'&&name!=='mixed'?roman:noto;
  const config={locale,bodyText:{fontFamily:family,hyphenation:{enabled:false}},
    headings:{fontFamily:family},layout:{layoutType:'single'},...settings};
  results.push({name,config,markdown,measure});
}
test('default','ko',normal,{},true);
test('mixed','en',normal,{},true);
test('body-only','ko','---\ntitle: '+text+'\n---\n\n'+end,{headings:{fontFamily:roman}});
test('latin','en','# A heading\n\nText.\n\n:::pagebreak\n\n'+end,{},true);
test('explicit-header','ko',end,slot('header',roman,text),true);
test('explicit-footer','ko',end,slot('footer',roman,text));
test('authored-coverage','ko',end,slot('header',noto,text));
test('absent','ko',end,slot('header',roman,text,'even'));
test('disabled','ko',normal,{header:{elements:[]},footer:{elements:[]}});
test('unavailable','en',end,slot('footer',roman,'अ'));
test('repeated','ko',Array(100).fill(end).join('\n\n:::pagebreak\n\n'),slot('header',roman,text),true);

function projection(doc){
  const bands=[];
  for(const [page,p] of doc.pages.entries())for(const kind of ['header','footer']){
    for(const block of p[kind]?.blocks??[])if(block.kind==='text')for(const line of block.lines){
      bands.push({page,kind,text:line.text,font:block.fontString,advance:line.width});
    }
  }
  const warnings=(doc.contentWarnings??[]).filter(w=>w.kind==='glyphFallback').map(w=>p.formatWarning(w));
  const found=p.glyphFallbacks(doc).map(g=>[g.family,g.weight,g.characters]);
  return {pages:doc.pages.length,bands,warnings,found};
}
for(const c of results){
  const build=()=>p.buildDocument({markdown:c.markdown},c.config);
  const view=projection(build());
  const compose=[],scan=[];
  if(c.measure&&process.argv.includes('--measure')){
    for(let i=-5;i<101;i++){
      const before=performance.now(),doc=build(),dt=performance.now()-before;
      const t=performance.now(),found=p.glyphFallbacks(doc),elapsed=performance.now()-t;
      if(i>=0){compose.push(dt);scan.push(elapsed);}
      assert.equal(found.length,view.found.length);
      assert.deepEqual(projection(doc),view);
    }
  }
  console.log(JSON.stringify({...c,view,...(compose.length?{cost:{compose,scan}}:{})}));
}
