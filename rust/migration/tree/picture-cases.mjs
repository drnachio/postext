// The requests whose printed pages `page-images.py cases` compares, one JSON
// line each, with the bytes of their pictures in `files`:
//   the nine stories from IDML files, from `idml-cases.mjs`,
//   the stored cases of `composed-sample.json`,
//   the 23 inputs of `../composed/cases.mjs` and the two school pages,
//   the chapters of the public books that have a `::::page`.
//   node picture-cases.mjs OUT.jsonl IDML.json [MORE.json]
// MORE is a file of `composed-cases.mjs`, or one of `../random/documents.py`
// (`*.jsonl`, a case in each line), added at the end. A picture without
// a file gets a drawing with its size, a different mark in each corner and
// two diagonals, so that a turned, mirrored or cropped picture shows.
import {createRequire} from 'node:module';
import {readFileSync,writeFileSync} from 'node:fs';
import {pathToFileURL} from 'node:url';
import {crc32,deflateSync} from 'node:zlib';
import {inputs} from '../composed/cases.mjs';
import {page8Fixture} from '../../../packages/postext/src/__tests__/composed/fixtures/page8.ts';
const root=new URL('../../../',import.meta.url);
const require=createRequire(new URL('packages/postext-cli/package.json',root));
const {openBundleZip,readBundle}=await import(pathToFileURL(require.resolve('postext/bundle')).href);
const [out,imported,more]=process.argv.slice(2);
const read=file=>JSON.parse(readFileSync(file,'utf8'));
const drawing=(w,h)=>`<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}" viewBox="0 0 ${w} ${h}">`+
  `<rect width="${w}" height="${h}" fill="#dfe9f2"/><path d="M0 0L${w} ${h}M0 ${h}L${w} 0" stroke="#44617b" stroke-width="${w/80}"/>`+
  `<rect width="${w/6}" height="${h/6}" fill="#b3261e"/><rect x="${w-w/6}" width="${w/6}" height="${h/6}" fill="#1b6e3c"/>`+
  `<circle cx="${w/10}" cy="${h-h/10}" r="${Math.min(w,h)/12}" fill="#e0a100"/></svg>`;
// The same marks in a picture of dots.
function dots(w,h){
  const at=(x,y)=>x<w/6&&y<h/6?[179,38,30]:x>w*5/6&&y<h/6?[27,110,60]:x<w/6&&y>h*5/6?[224,161,0]:
    Math.min(Math.abs(x/w-y/h),Math.abs(1-x/w-y/h))<.02?[68,97,123]:[223,233,242];
  const rows=[];
  for(let y=0;y<h;y++){rows.push(0);for(let x=0;x<w;x++)rows.push(...at(x,y));}
  const part=(type,body)=>{
    const data=Buffer.concat([Buffer.from(type),body]),size=Buffer.alloc(4),sum=Buffer.alloc(4);
    size.writeUInt32BE(body.length);sum.writeUInt32BE(crc32(data));
    return Buffer.concat([size,data,sum]);
  };
  const head=Buffer.from([0,0,0,0,0,0,0,0,8,2,0,0,0]);
  head.writeUInt32BE(w);head.writeUInt32BE(h,4);
  return Buffer.concat([Buffer.from([137,80,78,71,13,10,26,10]),part('IHDR',head),part('IDAT',deflateSync(Buffer.from(rows))),part('IEND',Buffer.alloc(0))]);
}
const base64=data=>Buffer.from(data).toString('base64');
const cases=[];
function add(key,{markdown,config,resources=[]},files=new Map){
  const bytes={};
  for(const {kind,svg,bitmap} of resources){
    const {fileId,width=200,height=120}=svg??bitmap??{};
    if(!fileId)continue;
    bytes[fileId]=base64(files.get(fileId)??(kind==='svg'?drawing:dots)(width,height));
  }
  cases.push({key,markdown,config,resources,files:bytes});
}
// EB Garamond has no letters of these scripts. A case that uses them is set
// in a face that does, or both engines would print empty boxes.
const scripts=[[/[\p{Script=Han}\p{Script=Hiragana}\p{Script=Katakana}]/u,'Noto Serif JP'],
  [/\p{Script=Arabic}/u,'Noto Naskh Arabic'],[/\p{Script=Hebrew}/u,'Open Sans']];
function readable({markdown,config,resources}){
  const [,family]=scripts.find(([letters])=>letters.test(markdown))??[];
  if(!family)return {markdown,config,resources};
  const named=JSON.parse(JSON.stringify(config),(key,value)=>/fontFamily$/i.test(key)&&value==='EB Garamond'?family:value);
  return {markdown,config:{...named,bodyText:{fontFamily:family,...named.bodyText}},resources};
}
for(const c of [...read(imported).cases,...read(new URL('composed-sample.json',import.meta.url))])add(c.key,readable(c));
for(const c of inputs)add('focused/'+c.key,readable(c));
for(const l of ['es','en'])add('school/'+l,page8Fixture(l));
for(const path of read(new URL('picture-books.json',import.meta.url))){
  const zip=openBundleZip(readFileSync(new URL('apps/web/public/'+path,root)));
  const {config,chapters,resources,blobs}=await readBundle(zip.manifest,zip.readFile);
  for(const [i,{markdown}] of chapters.entries())
    if(/^::::page/m.test(markdown))add(`${path.replace(/^cookbook\/|\/[^/]*$/g,'')}#${i+1}`,{markdown,config,resources},new Map(blobs.map(b=>[b.fileId,b.bytes??b.data])));
}
const added=!more?[]:more.endsWith('.jsonl')?readFileSync(more,'utf8').split('\n').filter(Boolean).map(l=>JSON.parse(l)):read(more).cases;
for(const c of added)add(c.key,readable(c));
writeFileSync(out,cases.map(c=>JSON.stringify(c)+'\n').join(''));
console.log(cases.length,'cases');
