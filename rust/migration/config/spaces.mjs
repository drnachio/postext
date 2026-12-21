// Compare the measured title, the display list and the original PDF backend.
// Run once per host with identical, offline static faces.
import {strict as assert} from 'node:assert';
import {readFileSync, writeFileSync, mkdirSync} from 'node:fs';
import {createRequire} from 'node:module';
import {join,resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {createHash} from 'node:crypto';
const root=new URL('../../../',import.meta.url);
const require=createRequire(new URL('packages/postext-cli/package.json',root));
const library=id=>import(pathToFileURL(require.resolve(id)).href);
const p=await library('postext'),fonts=await library('postext/shaping');
const b=await library('postext/bundle'),pdf=await library('postext-pdf');
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
await fonts.measureWithFontFiles({});
const family='Noto Sans KR',faces=new Map(),hashes={};
for(const weight of [400,700]){
  const face=readFileSync(join(resolve(process.argv[2]),weight+'-normal.ttf'));
  faces.set(weight,Uint8Array.from(face));
  hashes[weight]=createHash('sha256').update(face).digest('hex');
  fonts.noteMeasuredFace(family,weight,'normal',face);
  assert.ok(p.registerFontCoverage(family,weight,'normal',face));
}
const dir=process.argv[3];
mkdirSync(dir);
const date=new Date('2026-01-01T00:00:00Z');
const title='첫 번째 장',markdown='한지.\n';
const cases=[];
function add(name,content=title,mode,locale,measure=false,edition='ko'){
  const header={elements:[{kind:'text',id:'custom',parity:'all',content,
    fontFamily:family,fontWeight:700,fontSize:{value:8,unit:'pt'},italic:false,
    placement:{anchor:{to:'container',edge:'bottom-left'},offset:{y:{unit:'pt',value:-16}},
      size:{width:'auto',height:'auto'}}}]};
  const config={locale,bodyText:{fontFamily:family,shapingLanguage:mode},headings:{fontFamily:family},
    header,footer:{elements:[]}};
  const manifest={version:2,id:'spaces',locale:edition,name:'한지',chapters:[{file:'01.md',title}],
    configVersion:name==='legacy'?undefined:29,config};
  cases.push({name,markdown,manifest,measure});
}
add('legacy',title,undefined,undefined,true);
add('current',title);
add('host',title,'host','ko');
add('document',title,'document','ko',true);
add('english',title,'document','en');
add('ja',title,'document','ja');
add('edition',title,'host',undefined,false,'en');
for(const [key,text] of [['joined','첫번째장'],['several','첫 두 세 네 다섯 장'],['repeat','첫  번째   장'],
  ['latin','AV To office'],['mixed','A 첫 번째 장 B'],['hangul','첫 A 번째 B 장'],
  ['digits','제 12 장'],['nbsp','첫\u00a0번째\u00a0장'],['before','A 첫'],['after','첫 A']]){
  for(const mode of ['host','document'])add(key+'-'+mode,text,mode,'ko');
}
for(const c of cases){
  const read=await b.readBundle(c.manifest,async name=>{
    assert.equal(name,'01.md');return new TextEncoder().encode(markdown).buffer;
  });
  const [doc]=b.buildBundle(read);
  assert.equal(doc.pages.length,1);
  const block=doc.pages[0].header.blocks[0],line=block.lines[0];
  const page=p.documentDisplayList(doc)[0],scale=72/page.dpi;
  const item=page.items.find(i=>i.kind==='text'&&i.role==='header');
  const [row]=item.lines;
  assert.equal(row.text,line.text);
  assert.equal(row.width,line.width);
  assert.equal(row.x,block.bbox.x+line.xOffset);
  assert.equal(row.baseline,line.baselineY);
  assert.equal(row.runs.map(r=>r.text).join(''),line.text);
  const emit=()=>pdf.renderToPdf(doc,{date,fontProvider:async (name,w,slant)=>{
    assert.equal(name,family);assert.equal(slant,'normal');
    assert.ok(faces.has(w),'unknown weight '+w);
    return faces.get(w).slice();
  }});
  const first=Buffer.from(await emit());
  writeFileSync(join(dir,c.name+'.pdf'),first,{flag:'wx'});
  const ms=[];
  if(c.measure&&process.argv.includes('--measure')){
    for(let i=-5;i<101;i++){
      const before=performance.now(),bytes=await emit(),dt=performance.now()-before;
      if(i>=0)ms.push(dt);
      assert.ok(first.equals(Buffer.from(bytes)),'repeated PDF changed');
    }
  }
  console.log(JSON.stringify({...c,hashes,ms,bytes:first.length,text:line.text,
    mode:doc.config.bodyText.shapingLanguage??'document',x:row.x*scale,y:row.baseline*scale,
    width:row.width*scale,runs:row.runs.map(r=>[r.text,r.x*scale,r.width*scale])}));
}
