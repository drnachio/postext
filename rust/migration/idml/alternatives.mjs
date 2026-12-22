// Pin media, frame order and both parts of the picture identity in each writer.
// All reads, diagnostics, media checks and hashing are outside the export timer.
import {strict as assert} from 'node:assert';
import {mkdirSync,readFileSync,writeFileSync} from 'node:fs';
import {resolve,join} from 'node:path';
import {pathToFileURL} from 'node:url';
import {asset,backend,hash,id,p,require,root} from './controls.mjs';
import {families,inlineFace} from '../composed/inline-inputs.mjs';

const [dest,binding,...args]=process.argv.slice(2);
if(!binding)throw Error('Usage: alternatives.mjs FRESH-DIRECTORY original|SESSION [--smoke] [--combined-poster]');
const bytes=readFileSync(inlineFace);
const lamp=readFileSync(new URL('packages/postext-idml/corpus/pictures/lamp.png',root));
const source='Amanecer.\n\n::resource{id="lamp"}\n\nEl museo.';
const {SessionLibrary}=await import(pathToFileURL(require.resolve('postext/session')));
const lib=binding==='original'?null:backend==='native'?new SessionLibrary(require(resolve(binding))):
  await SessionLibrary.fromWasm(readFileSync(binding));
// Negative control for the intermediate #2594 writer, pinned to its
// generated asset. Keep the ordinary companion assertion strict.
const combined=args.includes('--combined-poster')&&!!lib;
const host=(lib?'rust-':'')+backend;
const shaping=await import(pathToFileURL(require.resolve('postext/shaping')));
if(!lib){
  await shaping.measureWithFontFiles({onUnmeasuredFont:f=>assert.fail(f)});
  for(const name of families)for(const weight of [400,600,700])for(const style of ['normal','italic'])
    shaping.noteMeasuredFace(name,weight,style,bytes);
}
const quoted='“Luz” & <mar> "azul" — Águila 灯';
const cases=[
  ['named','Lámpara al amanecer'],['literal',quoted],['literal-entity','A &amp; B'],
  ['spaces','  Agua y luz  '],['lines','Mar\tazul\nOrilla'],['caption',undefined],
  ['omitted',''],['whitespace','  '],['sentinel','$ID/'],['decoration','Hidden motif'],
  ['turn',quoted],['edge',quoted],['poster',quoted],['missing',quoted],
];
function preset(key,altText){
  const {config}=JSON.parse(readFileSync(new URL('../composed/reflow.json',import.meta.url)));
  config.page.height.value=224;
  config.resourceTypes=[{id:'art',name:'Imagen',numberingTemplate:'{n}',captionPrefix:'Lám. {n}'}];
  config.captionStyle={fontFamily:'Lora',fontSize:{value:9,unit:'pt'},gap:{value:3,unit:'pt'},
    lineHeight:{value:12,unit:'pt'}};
  const placement=key==='turn'?{rotate:'cw'}:key==='edge'?{plate:'trim'}:{position:'here'};
  const resource={id:'lamp',kind:'bitmap',typeId:'art',altText,caption:'Luz.',
    bitmap:{fileId:'lamp.png',width:200,height:240,format:'png'},placement,createdAt:0,updatedAt:0};
  if(key!=='named')resource.crop={x:0.1,y:0.2,width:0.8,height:0.5};
  if(key==='decoration')resource.decorative=true;
  if(key==='poster'){
    resource.kind='video';
    resource.video={poster:resource.bitmap,source:'file',url:'https://example.org/light.mp4'};
    delete resource.bitmap;
  }
  return {version:1,id:'light',name:'Light',locale:'es',configVersion:29,
    markdown:'one.md',config,resources:[resource]};
}

mkdirSync(dest);
const output=[];
for(const [key,alt]of cases)for(const images of ['embed','link']){
  const name=key+'-'+images, path=join(dest,name);
  mkdirSync(path);
  const presetFile=preset(key,alt);
  const {config,resources}=presetFile;
  const full=JSON.stringify(presetFile);
  const s=lib?.session();
  let view,send,readLinks,readWarnings;
  try{
    if(s){
      for(const family of families)s.registerFont(bytes,{family});
      const files=[['preset.json',Buffer.from(full)],['one.md',Buffer.from(source)]];
      if(key!=='missing')files.push(['lamp.png',lamp]);
      s.openProject(files);
      s.compose();
      const [page,index]=s.target('lamp',true).location;
      view=s.page(page,false,true).fragments[index];
      send=()=>s.export('idml',{idml:{images}});
      readLinks=()=>s.companions().map(({name},i)=>({path:name,bytes:s.companion(i)}));
      readWarnings=()=>s.exportDiagnostics().map(d=>d.code);
    }else{
      const doc=p.buildDocument({markdown:source,resources},config);
      const opts={docs:[doc],title:'Light',resources,images,
        resourceBytes:file=>key!=='missing'&&file==='lamp.png'?lamp:undefined};
      view=doc.pages.length;
      const warnings=[];
      const first=id.idmlDocument({...opts,onWarning:w=>warnings.push(w.code)});
      send=()=>id.idmlDocument(opts).bytes;
      readLinks=()=>first.links;
      readWarnings=()=>warnings;
    }
    const row={name,input:hash(full),view:hash(JSON.stringify(view)),alt:alt??null,
      decorative:key==='decoration',images,ms:[]};
    let packed;
    try{
      packed=send();
    }catch(error){
      if(key!=='missing'||!s||!error.code)throw error;
      output.push({...row,error:error.code});
      continue;
    }
    const n=args.includes('--smoke')?3:101;
    for(let i=0;i<5+n;i++){
      const t=performance.now();
      const data=send();
      const dt=performance.now()-t;
      if(i>=5)row.ms.push(+dt.toFixed(6));
      assert.ok(Buffer.from(packed).equals(data),name+' nondeterministic package');
    }
    const links=readLinks(),original=readWarnings();
    for(const link of links){
      if(combined&&key==='poster'){
        assert.equal(link.path,'Links/postext-vector-1.svg');
        assert.equal(hash(link.bytes),'794b0dc54a95340880a3cf169f7bdfdc346a5d7476e5ddf3f1cbe1e43fd143c9');
        writeFileSync(join(path,'combined.svg'),link.bytes,{flag:'wx'});
        continue;
      }
      assert.equal(hash(link.bytes),hash(lamp),link.path);
      assert.equal(link.path,'Links/lamp.png');
    }
    const model=id.readIdml(packed);
    const frames=[...id.itemIndex(model).values()].map(q=>q.item).filter(q=>q.contentType==='GraphicType');
    const book=id.idmlToPostext(model,{layout:'pages',linkBytes:link=>links.find(q=>q.path==='Links/'+link.name)?.bytes});
    if(key==='poster')assert.deepEqual(book.resources.map(r=>r.kind),[combined?'svg':'bitmap']);
    const descriptions=book.resources.map(r=>r.altText??null);
    const parsed=frames.map(f=>[f.name??null,f.altText??null]);
    writeFileSync(join(path,'book.idml'),packed,{flag:'wx'});
    output.push({...row,...asset(packed),original,parsed,descriptions,links:links.map(v=>[v.path,hash(v.bytes)])});
  }finally{s?.close();}
}
writeFileSync(join(dest,'results.json'),JSON.stringify({host,media:hash(lamp),output},null,2)+'\n',{flag:'wx'});
console.log(host,output.length,'exports',output.filter(q=>q.error).length,'missing');
