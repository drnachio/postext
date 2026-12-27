// Load only pinned faces: those of the independent named-frame controls,
// of the published recipes and of the comics. Missing families are evidence, never a request to the network.
import {strict as assert} from 'node:assert';
import {createHash} from 'node:crypto';
import {readFileSync} from 'node:fs';
import {isAbsolute,join} from 'node:path';
import {fileURLToPath,pathToFileURL} from 'node:url';

const root=fileURLToPath(new URL('../../../',import.meta.url));

export const hash=b=>createHash('sha256').update(b).digest('hex');
const cache=process.env.POSTEXT_NAMED_FONTS;
const dist=process.env.POSTEXT_LETTER_DIST;
assert(cache && dist,'provide POSTEXT_NAMED_FONTS and POSTEXT_LETTER_DIST');
export const load=name=>import(pathToFileURL(join(dist,name+'.js')));
export const p=await load('index');
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
const fonts=await load('shaping/index');
const {registerStrikeout}=await load('fonts/strikeout');
export const missing=new Set();
await fonts.measureWithFontFiles({onUnmeasuredFont:f=>missing.add(f)});
const pin=readFileSync(new URL('../baseline/composed/named.sha256',import.meta.url),'utf8');
const profile=readFileSync(new URL('../composed/named-faces.json',import.meta.url));
export const signature=hash(profile);
assert.ok(pin.split('\n').some(line=>line.trim().split(/\s+/).join(' ')===signature+' named-faces.json'));
const {version,faces}=JSON.parse(profile);
assert.equal(version,1);
assert.equal(faces.length,132);
// Families of the published recipes. `postext fonts <family> --weights …
// --cache-dir $POSTEXT_NAMED_FONTS/public` fetches them.
const published=JSON.parse(readFileSync(new URL('public-faces.json',import.meta.url),'utf8'));
// The other families of the recipes are many and large. The replay of every
// public chapter asks for them.
if(process.env.POSTEXT_RECIPE_FACES)published.push(...JSON.parse(readFileSync(new URL('recipe-faces.json',import.meta.url),'utf8')));
// The stored chapters are set in the faces of the command-line package.
const cli=process.env.POSTEXT_FACES==='cli';
// The faces of one book, `[{family,weight,style,file}]`, take the place of
// the pinned faces of their families.
const own=process.env.POSTEXT_BOOK_FACES?JSON.parse(readFileSync(process.env.POSTEXT_BOOK_FACES,'utf8')):[];
const replaced=new Set(own.map(f=>f.family));
// The faces loaded, for a host that also paints with them.
export const loaded=[];
for(const face of own)face.file=isAbsolute(face.file)?face.file:join(root,face.file);
for(const face of [...(cli?faces.filter(f=>f.origin==='cli'):[...faces,...published]).filter(f=>!replaced.has(f.family)),...own]){
  const path=own.includes(face)?face.file:face.origin==='cli'?new URL('../../../packages/postext-cli/fonts/'+face.file,import.meta.url):join(cache,face.file);
  let bytes=readFileSync(path);
  if(own.includes(face)&&face.file.endsWith('.woff2'))bytes=await fonts.decompressWoff2(bytes);
  if(!own.includes(face)){
    assert.equal(bytes.length,face.bytes,face.file);
    assert.equal(hash(bytes),face.sha256,face.file);
  }
  loaded.push({...face,bytes});
  // `range` has the weights of a variable face, and `variations` the
  // families that fontVariations makes from it.
  if(face.variations)p.noteFontInstances(face.family,bytes);
  for(const name of face.variations??[])
    assert(fonts.noteMeasuredFace(name,face.range,face.style,bytes,p.familyFaceSettings(name)),name);
  assert(fonts.noteMeasuredFace(face.family,face.range??face.weight,face.style,bytes),face.file);
  registerStrikeout(face.family,face.weight,face.style,bytes);
  // The figures of `figureStyle` are families of their own.
  for(const figures of [['lnum'],['tnum'],['onum'],['pnum'],['lnum','tnum'],['onum','tnum'],['lnum','pnum'],['onum','pnum']]){
    const featureSettings=figures.map(f=>`"${f}"`).join(', ');
    assert(fonts.noteMeasuredFace(`${face.family}@${figures.join('+')}`,face.range??face.weight,face.style,bytes,{featureSettings}),face.file);
  }
}
// Lettering of the comics, from the files of the repository.
const latin=new Set(['Bangers','Comic Neue']);
for(const face of JSON.parse(readFileSync(new URL('comic-faces.json',import.meta.url),'utf8'))){
  if(cli&&!latin.has(face.family))continue;
  const bytes=readFileSync(new URL('../../../'+face.file,import.meta.url));
  assert.equal(hash(bytes),face.sha256,face.file);
  const sfnt=await fonts.decompressWoff2(bytes);
  loaded.push({...face,bytes:sfnt});
  registerStrikeout(face.family,face.weight,face.style,sfnt);
  assert(fonts.noteMeasuredFace(face.family,face.weight,face.style,sfnt),face.file);
}
const {findOpenerHeading}=await load('pipeline/pages/headerFooter/openerTitle');
const {createHeadingLevelResolver,flowHeadingStyleId}=await load('pipeline/sections/headingStyles');

// A default page-spanning title can also generate a slot. Keep it
// separate from slots selected by an actual advanced design.
export function* openings(doc){
  const levels=createHeadingLevelResolver(doc.config);
  for(const page of doc.pages){
    const first=page.openerBand && findOpenerHeading(page,levels);
    for(const col of page.columns)for(const b of col.blocks){
      if(b.type!=='heading'||!b.headingLevel)continue;
      const owner=first?.block===b;
      const slot=owner?page.openerBand:b.designOverlay;
      if(!slot)continue;
      const style=flowHeadingStyleId(b);
      const design=levels.forLevel(b.headingLevel,style)?.advancedDesign;
      const advanced=!!(design?.enabled&&design.slot?.elements?.length);
      yield {page:page.index,column:col.index,level:b.headingLevel,style,owner,advanced,slot,block:b};
    }
  }
}
