// The findings of 1.x on published books, whole and chapter by chapter, for
// `replay.py` to compare with those of the example document_tree.
//
//   bun replay.mjs read CASES.jsonl BOOK...    the books as cases; an archive,
//                                              or a folder with a preset.json,
//                                              `#LOCALE` for one edition
//   document_tree CASES.jsonl WANTED.jsonl --scores
//   bun ../tree/scores.mjs CASES.jsonl WANTED.jsonl
//   bun replay.mjs set CASES.jsonl EXPECTED.jsonl
//   document_tree CASES.jsonl OWN.jsonl --findings
//   python3 replay.py EXPECTED.jsonl OWN.jsonl
//   POSTEXT_FACES=cli bun replay.mjs stored layouts.json
//
// `small.py` makes the cases of the small layouts from the unit tests of 1.x.
//
// The last one writes again what 1.x says of the small books that
// `tests/layouts_of_findings.rs` composes, in the faces of the command. A
// book with `faces` of its own comes after those without.
// The faces are those of `../openers/faces.mjs`. POSTEXT_BOOK_FACES names
// those of one book, as `../tree/presets.ts` writes them.
import {appendFileSync,readFileSync,statSync,writeFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {join} from 'node:path';
import {createCiteprocEngine,STYLES,LOCALES} from '../../../packages/postext-citeproc/dist/index.js';

process.env.POSTEXT_RECIPE_FACES='1';
const [,,command,file,...books]=process.argv;
// As the command does: the canvas paints, for the marks of Arabic, before
// the font files take its measures.
const {createCanvas,GlobalFonts}=createRequire(new URL('../../../packages/postext-cli/package.json',import.meta.url))('@napi-rs/canvas');
globalThis.OffscreenCanvas=class{constructor(width,height){return createCanvas(width,height);}};
const {load,loaded,p}=await import('../openers/faces.mjs');
const {openBundleZip,readBundle,buildBundle}=await load('bundle/index');

if(command==='read'){
  writeFileSync(file,'');
  let cases=0;
  // A book may name languages that it has no text in.
  const seen=new Set();
  for(const name of books){
    const [path,asked]=name.split('#');
    const folder=statSync(path).isDirectory();
    const {manifest,readFile}=folder
      ?{manifest:JSON.parse(readFileSync(join(path,'preset.json'),'utf8')),readFile:async f=>new Uint8Array(readFileSync(join(path,f))).buffer}
      :openBundleZip(readFileSync(path));
    for(const locale of asked?[asked]:manifest.locales??[undefined]){
      const {config,resources=[],chapters=[],locale:own}=await readBundle(manifest,readFile,locale?{locale}:{});
      // An archive can hold a design and no text.
      if(!chapters.length)continue;
      const catalog=resources.map(({createdAt,updatedAt,...r})=>r);
      const key=path.replace(/^.*?public\//,'')+(locale?'#'+locale:'');
      const start=manifest.localized?.[own]?.start??manifest.start;
      const put=(key,chapters,start)=>{
        const rest=JSON.stringify([chapters,config,catalog]);
        if(seen.has(rest))return;
        seen.add(rest);
        appendFileSync(file,JSON.stringify({key,locale:own,chapters,config,resources:catalog,...(start?{start}:{})})+'\n');
        cases++;
      };
      const texts=chapters.map(({title,file,markdown})=>({title,file,markdown}));
      put(key,texts,start);
      if(texts.length>1)texts.forEach((c,i)=>put(key+'/'+i,[c]));
    }
  }
  console.log(cases,'cases');
}else if(command==='set'||command==='stored'){
  // Each face says which characters it has.
  for(const {family,weight,range,style,bytes} of loaded){
    GlobalFonts.register(Buffer.from(bytes),family,{weight:String(range??weight),style});
    p.registerFontCoverage(family,range??weight,style,new Uint8Array(bytes));
  }
  await p.initMathEngine();
  await p.initMusicEngine();
  p.registerCitationEngine(createCiteprocEngine({styles:STYLES,locales:LOCALES}));
  if(command==='set'){
    const out=books[0];
    writeFileSync(out,'');
    for(const line of readFileSync(file,'utf8').split('\n').filter(Boolean)){
      const found=JSON.parse(line);
      let findings=null,error;
      try{findings=await told(found);}catch(e){error=String(e.stack??e).slice(0,400);}
      appendFileSync(out,JSON.stringify({key:found.key,findings,error})+'\n');
    }
  }else{
    const all=JSON.parse(readFileSync(file,'utf8'));
    for(const book of all.books){
      const {text:markdown,config,resources=[],faces=[]}=book;
      for(const {family,file} of faces){
        const bytes=readFileSync(new URL('../../../'+file,import.meta.url));
        GlobalFonts.register(bytes,family);
        p.registerFontCoverage(family,400,'normal',new Uint8Array(bytes));
      }
      const found=await told({chapters:[{title:'One',file:'1.md',markdown}],config,resources,locale:config.locale??'en'});
      book.findings=found.filter(w=>all.kinds.includes(w.kind)).map(({chapter,blockId,...w})=>w);
    }
    writeFileSync(file,JSON.stringify(all,null,1)+'\n');
  }
}else throw Error('read, set or stored');
process.exit(0);

async function told({chapters,config,resources,locale,start}){
  await p.loadContentWordLists?.({markdown:chapters.map(c=>c.markdown).join('\n'),resources});
  const docs=buildBundle({chapters,config,resources,locale,...(start?{start}:{})},{cache:p.createMeasurementCache()});
  const findings=[];
  let before=0;
  docs.forEach((doc,chapter)=>{
    // The page counts from the start of the book.
    const placed=w=>w.pageIndex===undefined?{chapter,...w}:{chapter,...w,pageIndex:w.pageIndex+before};
    for(const w of [...doc.warnings??[],...doc.contentWarnings??[]])findings.push(placed(w));
    // Each chapter tells again of the settings of the book.
    for(const w of doc.configWarnings??[])findings.push({setting:true,...w});
    before+=doc.pages.length;
  });
  return findings;
}
