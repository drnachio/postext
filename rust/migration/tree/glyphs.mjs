// Print each case of a file as a PDF with 1.x, `OUT/<number of the case>.pdf`.
// The example document_tree prints the same file with `--pdf`, and glyphs.py
// compares the letters of both.
//   POSTEXT_ENGINE=wasm POSTEXT_NAMED_FONTS=… POSTEXT_LETTER_DIST=… node glyphs.mjs CASES.jsonl OUT
import {registerHooks} from 'node:module';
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
const {p,load,loaded}=await import('../openers/faces.mjs');
const {renderToPdf}=await import('../../../packages/postext-pdf/dist/index.js');
const {createCiteprocEngine,STYLES,LOCALES}=await import('../../../packages/postext-citeproc/dist/index.js');
const {buildBundle}=await load('bundle/index');
await p.initMathEngine();
await p.initMusicEngine();
p.registerCitationEngine(createCiteprocEngine({styles:STYLES,locales:LOCALES}));
const POINT=new Uint8Array(Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAAAAAA6fptVAAAACklEQVR4nGP4DwABAQEAsTj2FAAAAABJRU5ErkJggg==','base64'));
const faces=(family)=>loaded.filter(f=>f.family.toLowerCase()===family.toLowerCase());
const fontProvider=async(family,weight,style)=>{
  const all=faces(family).length?faces(family):faces('open sans');
  const slanted=all.filter(f=>f.style===style),own=slanted.length?slanted:all;
  const [first]=p.cssWeightOrder(weight,own.map(f=>f.weight));
  return new Uint8Array(own.find(f=>f.weight===first).bytes);
};
const [input,out]=process.argv.slice(2);
for(const [n,line] of readFileSync(input,'utf8').split('\n').filter(Boolean).entries()){
  const {key,markdown,config,resources,locale,chapters}=JSON.parse(line);
  try{
    const doc=chapters?buildBundle({chapters,config,resources,locale},{cache:p.createMeasurementCache()})[0]:p.buildDocument({markdown,resources},config);
    writeFileSync(`${out}/${n}.pdf`,await renderToPdf(doc,{fontProvider,resourceBytes:()=>POINT,date:new Date(0)}));
  }catch(e){console.error(`${key}: ${String(e.stack).slice(0,300)}`);}
}
