// Exercise the two 1.x hosts and the native and WebAssembly session bindings.
import assert from 'node:assert/strict';
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {join,resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {createHash} from 'node:crypto';
const hash=data=>createHash('sha256').update(data).digest('hex');
const root=new URL('../../../',import.meta.url);
const read=file=>readFileSync(new URL(file,root));
const load=id=>import(pathToFileURL(join(process.env.POSTEXT_LETTER_DIST,id+'.js')));
const {openBundleZip,readBundle}=await load('bundle/index');
const p=await load('index'),shaping=await load('shaping/index');
const families=[
  ['IM Fell English','IMFellEnglish-Regular.ttf','fe9705bbde51af802719246d4608d08d37bde956ab99d9a590da996a5221a24c'],
  ['IM Fell English','IMFellEnglish-Italic.ttf','47cd75dce54b1f2e0831359d22d5e688f519d68ae45706b664fd310fd0e3ccf7'],
  ['IM Fell English SC','IMFellEnglishSC-Regular.ttf','102324fb5434bb5da7963533426b0ad44c85bbc9e7755067535c9d11464a176b'],
  ['IM Fell Great Primer','IMFeGPit28P.ttf','a3c1cd9fc694e6f090923423ed8e4dc203c6ccc74ea246ee86279068302fe23d'],
  ['IM Fell Great Primer','IMFeGPrm28P.ttf','5c6de386acb87550ded558f701d288ec1ce7ffa9ec4b160ae06ee3728a1784b2'],
  ...['400','400i','600','700','700i'].map(w=>['Open Sans','OpenSans-'+w+'.ttf']),
  ...['400','400i','700','700i'].map(w=>['EB Garamond','EBGaramond-'+w+'.ttf'])
];
const fonts=families.map(([family,file,pin])=>{
  const data=file.startsWith('IMFeGP')?readFileSync(join(process.env.POSTEXT_PRIMER,file)):
    read((pin?'apps/web/public/presets/paradise-lost/fonts/':'packages/postext-cli/fonts/')+file);
  if(pin)assert.equal(hash(data),pin,file);
  return {file,family,weight:Number(/-(\d+)i?\.ttf$/.exec(file)?.[1]??400),
    italic:/Italic|it28P|i\.ttf/.test(file),data};
});
const missing=new Set();
await shaping.measureWithFontFiles({onUnmeasuredFont:f=>missing.add(f)});
for(const {family,weight,italic,data,file} of fonts)assert(shaping.noteMeasuredFace(family,weight,italic?'italic':'normal',data),file);

const pt=value=>({value,unit:'pt'});
const plain={locale:'en',page:{dpi:72,width:pt(280),height:pt(224),
  margins:{top:pt(20),bottom:pt(20),left:pt(20),right:pt(20)}},
  layout:{layoutType:'single'},header:{elements:[]},footer:{elements:[]},
  bodyText:{fontFamily:'Open Sans',fontSize:pt(10),lineHeight:pt(15),textAlign:'left',
    firstLineIndent:pt(0),hyphenation:{enabled:false}},
  headings:{fontFamily:'Open Sans',balancing:{enabled:false},levels:[{level:1,span:'column',breakBefore:{enabled:false}}]},
  calloutStyles:[{id:'verse',title:'',keepTogether:false}]};
const verse=n=>Array.from({length:n},(_,i)=>'Verse '+(i+1)+'.').join('\\\n');
const gap=n=>n?':::space{lines='+n+'}':':::space';
const page=':::pagebreak',column=':::columnbreak';
const stanza='Dawn at sea.',end='Light on the water.';
const note=':::callout{type="verse" title="Sailings"}\n'+stanza+'\n\n'+end+'\n:::';
async function* examples(){
  for(const lang of ['en','es']){
    const archive=read('apps/web/public/cookbook/shaped-verse/'+lang+'/shaped-verse.postext');
    const zip=openBundleZip(archive);
    const {config,resources=[],chapters}=await readBundle(zip.manifest,zip.readFile);
    assert.equal(chapters.length,1);
    assert.equal(resources.length,0);
    yield {key:lang,lang,archive,markdown:chapters[0].markdown,config};
  }
  for(const [key,parts] of [
    ['simple',[stanza,gap(),end]],
    ['fraction',[stanza,gap('١.٥'),end]],
    ['sum',[stanza,gap(2),gap('۰.۵'),end]],
    ['overflow',[stanza,gap(20),end]],
    ['title',[stanza,gap(6),'## Harbour',end]],
    ['break',[stanza,page,'## Coastal notes',end]],
    ['combined',[stanza,gap(3),page,gap(2),end]],
    ['twice',[stanza,page,page,end]],
    ['leading',[gap(2),page,stanza,end,gap(3)]],
    ['column',[stanza,gap(3),column,end]],
    ['implicit',[verse(12),end]],
    ['split',[stanza,gap(2),verse(27),end]],
    ['note',[stanza,gap(2),note]],
    ['note-page',[stanza,page,note]],
    ['note-child',[stanza,':::callout{type="verse" title="Sailings"}\n'+gap(2)+'\n\n'+end+'\n:::']],
    ['inner',[stanza,':::callout{type="verse" title="Sailings"}\n'+stanza+'\n\n'+gap(3)+'\n\n'+end+'\n:::']],
    ['link',['A [chart](https://example.org/tide).',gap(3),'**Breaking** waves.']],
    ['list',[stanza,gap(2),'- North\n- South',end]],
  ])yield {key,lang:'en',markdown:parts.join('\n\n'),config:plain};
}
function revision(markdown){
  const at=markdown.indexOf(':::space');
  if(at>=0){
    const from=markdown.indexOf('\n',at);
    return {start:at,end:from<0?markdown.length:from,text:':::space{lines=2.75}'};
  }
  const pos=markdown.indexOf(page);
  if(pos>=0)return {start:pos,end:pos+page.length,text:gap(2)};
  const start=markdown.lastIndexOf(end);
  assert(start>=0);
  return {start,end:start,text:page+'\n\n'};
}

const [dest,host,...flags]=process.argv.slice(2);
assert(dest&&host,'Use directives.mjs FRESH_DIRECTORY reference|BINDING [--smoke]');
const iterations=flags.includes('--smoke')?1:101;
const original=host==='reference';
const out=resolve(dest);
mkdirSync(out);
const {renderToEpub}=await import('../../../packages/postext-epub/dist/index.js');
let lib;
if(!original){
  const {createRequire}=await import('node:module');
  const require=createRequire(new URL('../../../packages/postext-cli/package.json',import.meta.url));
  const {SessionLibrary}=await import(pathToFileURL(require.resolve('postext/session')));
  lib=host.endsWith('.node')?new SessionLibrary(require(resolve(host))):await SessionLibrary.fromWasm(readFileSync(host));
}
async function measure(dir,name,run){
  const first=Buffer.from(await run());
  writeFileSync(join(dir,name),first,{flag:'wx'});
  const ms=[];
  for(let n=iterations===1?0:-4;n<iterations;n++){
    const t=performance.now();
    const data=await run();
    const dt=performance.now()-t;
    assert(first.equals(Buffer.from(data)),name);
    if(n>=0)ms.push(dt);
  }
  ms.sort((a,b)=>a-b);
  return {bytes:first.length,sha256:hash(first),ms:[0.5,0.95,0.99].map(q=>ms[Math.floor(q*(ms.length-1))])};
}

const cases=flags.includes('--outline')?(await import('./outline.mjs')).outlines(plain,pt,(await load('bundle/index')).createBundle):examples();
const results=[],fixtures=[];
const files=flags.includes('--reader-input')&&!original;
if(files)fonts.forEach(({data},i)=>writeFileSync(join(out,'font-'+i),data,{flag:'wx'}));
for await(const {key,lang,archive,markdown,config,rest=[],edit:change} of cases){
  const edit=change??revision(markdown),next=markdown.slice(0,edit.start)+edit.text+markdown.slice(edit.end);
  const title='Read '+key;
  const metadata={title,creators:['A. Writer'],language:lang,identifier:'urn:uuid:3b9b8a2c-7f5e-4d43-9a3e-6a1f1f0c2b11',
    modified:'2026-01-01T00:00:00Z'};
  if(files){
    writeFileSync(join(out,'source-'+fixtures.length),archive??markdown,{flag:'wx'});
    const bytes=at=>Buffer.byteLength(markdown.slice(0,at));
    fixtures.push({key,metadata,config,archive:!!archive,
      edit:{start:bytes(edit.start),end:bytes(edit.end),text:edit.text}});
  }
  const s=lib?.session();
  try{
    if(s){
      for(const {data,family,weight,italic} of fonts)s.registerFont(data,{family,weight,italic});
      if(archive)s.open(archive,{kind:'bundle',locale:lang});
      else s.open(markdown,{kind:'markdown',config,locale:lang});
    }
    for(const [rev,text] of [markdown,next].entries()){
      const id=key+'-'+rev;
      const dir=join(out,id);
      mkdirSync(dir);
      const input=hash(JSON.stringify([hash(archive??''),config,text,metadata]));
      const profile={id,input};
      if(s){
        const info=rev?s.edit({chapter:0,unit:'utf16',...edit}):s.compose();
        const view=info.summary??info;
        profile.pages=view.pages;
        profile.diagnostics=view.diagnostics;
        const options={metadata,embedFonts:false};
        for(const [name,format] of [['flow.epub','epub'],['flow.html','html-flow'],['fixed.html','html']]){
          profile[name]=await measure(dir,name,()=>s.export(format,options));
        }
      }else{
        missing.clear();
        const docs=[text,...rest].map(markdown=>p.buildDocument({markdown},config));
        const [doc]=docs;
        assert(docs.every(d=>d.converged),id);
        assert.equal(missing.size,0,[id,...missing].join(' '));
        profile.pages=docs.reduce((n,d)=>n+d.pages.length,0);
        profile.directives=docs.flatMap(d=>d.blocks).filter(b=>b.pageBreakBefore||b.spaceBefore)
          .map(b=>[b.contentIndex,b.type,b.spaceBefore??0,!!b.pageBreakBefore]);
        profile['flow.epub']=await measure(dir,'flow.epub',()=>renderToEpub(docs,{
          layout:'reflowable',metadata:{...metadata,modified:new Date(metadata.modified)}}));
        profile['fixed.html']=await measure(dir,'fixed.html',()=>docs.map(d=>p.renderToHtml(d,{mode:'single'})).join(''));
      }
      results.push(profile);
    }
  }finally{s?.close();}
}
if(files){
  const descriptors=fonts.map(({family,weight,italic})=>({family,weight,italic}));
  writeFileSync(join(out,'reader.json'),JSON.stringify({descriptors,fixtures}),{flag:'wx'});
}
const report={iterations,faces:Object.fromEntries(fonts.map(f=>[f.file,hash(f.data)])),results};
writeFileSync(join(out,'run.json'),JSON.stringify(report,null,2)+'\n',{flag:'wx'});
console.log(original?p.activeEngineKind():host.split('/').pop(),results.length,'states');
