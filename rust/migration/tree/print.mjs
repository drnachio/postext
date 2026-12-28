// Print each case of a file as a PDF with 1.x, `OUT/<number of the case>.pdf`,
// in every pinned face. `crates/engine/examples/case_pages.rs` prints the same
// files with the native engine; its header describes a case.
//   POSTEXT_ENGINE=wasm POSTEXT_NAMED_FONTS=… POSTEXT_LETTER_DIST=… node print.mjs CASES.jsonl OUT
// What a case could not print, and the faces it asked for in vain, go to the
// standard error.
import {createRequire,registerHooks} from 'node:module';
import {readFileSync,writeFileSync} from 'node:fs';
import {pathToFileURL} from 'node:url';
process.env.POSTEXT_RECIPE_FACES='1';
// The PDF writer has to load the same copy of `postext` as the layout.
const dist=new URL(pathToFileURL(process.env.POSTEXT_LETTER_DIST).href+'/');
const {exports}=JSON.parse(readFileSync(new URL('../../../packages/postext/package.json',import.meta.url)));
registerHooks({resolve(name,context,next){
  const entry=/^postext(\/|$)/.test(name)&&exports['.'+name.slice(7)]?.default;
  return next(entry?new URL(entry.replace('./dist/',''),dist).href:name,context);
}});
const {p,load,loaded,missing}=await import('../openers/faces.mjs');
const {renderToPdf}=await import('../../../packages/postext-pdf/dist/index.js');
const {createCiteprocEngine,STYLES,LOCALES}=await import('../../../packages/postext-citeproc/dist/index.js');
const {Resvg}=createRequire(new URL('../../../packages/postext-cli/package.json',import.meta.url))('@resvg/resvg-js');
await p.initMathEngine();
await p.initMusicEngine();
p.registerCitationEngine(createCiteprocEngine({styles:STYLES,locales:LOCALES}));
const families=new Map;
for(const face of loaded){
  const name=face.family.toLowerCase();
  families.set(name,[...families.get(name)??[],face]);
}
const fontProvider=async(family,weight,style)=>{
  const all=families.get(family.toLowerCase())??families.get('open sans');
  const slanted=all.filter(f=>f.style===style),faces=slanted.length?slanted:all;
  const [first]=p.cssWeightOrder(weight,faces.map(f=>f.weight));
  return new Uint8Array(faces.find(f=>f.weight===first).bytes);
};
const rasterizeSvg=async(bytes,width)=>new Resvg(typeof bytes==='string'?bytes:Buffer.from(bytes),{fitTo:{mode:'width',value:Math.round(width)}}).render().asPng();
const [input,out]=process.argv.slice(2);
for(const [n,line] of readFileSync(input,'utf8').split('\n').filter(Boolean).entries()){
  const {key,markdown,config,resources,files}=JSON.parse(line);
  missing.clear();
  const said=new Set;
  try{
    const bytes=id=>files[id]&&new Uint8Array(Buffer.from(files[id],'base64'));
    const doc=p.buildDocument({markdown,resources},config);
    writeFileSync(`${out}/${n}.pdf`,await renderToPdf(doc,{fontProvider,rasterizeSvg,resourceBytes:bytes,
      date:new Date(0),onWarning:w=>said.add(w.kind+' '+(w.family??w.message??''))}));
  }catch(e){said.add(String(e.stack).slice(0,300));}
  for(const text of [...missing].map(f=>'no face for '+f).concat([...said]))console.error(`${key}: ${text}`);
}
