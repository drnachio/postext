// Driver for a customer-style folder ZIP outside the Adobe document ZIP.
// Build the shared-table fixture with the 1.x tests, outside the timers.
import {strict as assert} from 'node:assert';
import {mkdirSync,readFileSync,writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {buildCollection,repoFont} from '../../../packages/postext-idml/src/package/collection.test-helper.ts';
import {asset,backend,encode,hash,id,initMs,require,root,timer} from './controls.mjs';
const {zipSync,unzipSync,strFromU8,strToU8}=require('fflate');
const [dest,...flags]=process.argv.slice(2);
if(!dest)throw Error('Usage: archive.mjs NEW-DIRECTORY [--smoke]');
mkdirSync(dest);
const iterations=flags.includes('--smoke')?2:101;
const samples={},measure=timer(samples,iterations);
const zip=files=>zipSync(files,{mtime:new Date(2000,0,1),level:6});
const bytes=path=>new Uint8Array(readFileSync(new URL('packages/postext-idml/'+path,root)));
const doc=unzipSync(bytes('src/__fixtures__/reference.idml'));
const fonts='Resources/Fonts.xml';
doc[fonts]=strToU8(strFromU8(doc[fonts]).replaceAll('MinionPro-Regular','Amiri-Regular').replaceAll('MinionPro-Bold','Amiri-Bold'));
const family=buildCollection(['Amiri-Regular.ttf','Amiri-Bold.ttf'].map(repoFont));
const photo=name=>bytes('corpus/pictures/'+name+'.png');
const files={
  'Shop/older/Copy.idml':bytes('src/__fixtures__/corpus/links-notes.idml'),
  'Shop/Book.IDML':zip(doc),
  'Shop/Book.indd':Uint8Array.of(6,6,0xed,0xf5),
  'Shop/Links/Cafe\u0301.png':photo('sea'),
  'Shop/older/Links/Café.png':photo('lamp'),
  'Shop/older/Links/lamp.png':photo('lamp'),
  'Shop/older/Links/sea.png':photo('sea'),
  'Shop/Document fonts/Amiri.ttc':family,
  'Shop/Document fonts/Old Face':new Uint8Array(4),
  'Shop/Document fonts/OFL.txt':strToU8('fixture'),
  'Shop/Fonts/Aref.otf':repoFont('ArefRuqaa-Bold.ttf'),
  'Shop/Fonts/Readme.pfb':Uint8Array.of(128,1),
  'Shop/._Junk.idml':Uint8Array.of(0),
  '__MACOSX/Shop/Junk.otf':Uint8Array.of(1),
  'Shop/.DS_Store':Uint8Array.of(2),
};
const input=zip(files);
writeFileSync(join(dest,'shop.zip'),input);
const archive=measure('open',()=>id.openIdmlArchive(input));
const {documents,indd,fonts:paths}=archive;
const queries=[
  ['CAF%C3%89.PNG',null,documents[1]],['café.png',null,documents[0]],
  ['café.png','file:///My%20Book/older/Links/Cafe%CC%81.png',documents[0]],
  ['renamed','C:\\Folder\\Links\\sea.png',null],['absent',null,null],['Book.indd',null,null],
];
const resolve=()=>queries.map(([name,uri,path])=>archive.linkBytes({name,uri},path));
const links=measure('links',resolve);
const cold=measure('openAndRead',()=>{
  const next=id.openIdmlArchive(input);
  return [...next.documents.map(path=>next.document(path)),...next.fontFiles().map(f=>f.bytes)];
});
const faces=measure('split',()=>id.splitFontCollection(family));
assert.equal(faces.length,2);
assert.ok(faces.every(f=>f.bytes));
const members=archive.fontFiles();
const inspect=()=>[...members.map(f=>id.readFontFace(f.name,f.bytes)),...faces.map(f=>id.readFontFace('Amiri.ttf',f.bytes))];
const metadata=measure('metadata',inspect);
const info={documents,indd,fonts:paths,files:archive.files.map(path=>[path,archive.size(path)]),
  sizes:[archive.size(''),archive.size('absent')??null],links,cold,faces,metadata};
const sections={};
function control(name,data){
  const value=encode(data);
  writeFileSync(join(dest,name+'.json'),value);
  sections[name]={length:Buffer.byteLength(value),sha256:hash(value)};
}
control('queries',queries);
control('archive',info);
for(const [i,path] of documents.entries()){
  const source=archive.document(path);
  const model=id.readIdml(source);
  const options={linkBytes:link=>archive.linkBytes(link,path),fontFiles:members};
  const result=measure('convert'+i,()=>id.idmlToPostext(model,options));
  control('doc'+i,result);
}
console.error(backend,documents,paths,sections.archive.sha256.slice(0,12));
console.log(JSON.stringify({backend,runtime:process.version,iterations,initMs,input:asset(input),sections,
  samples,rss:process.memoryUsage().rss,peakKiB:process.resourceUsage().maxRSS}));
