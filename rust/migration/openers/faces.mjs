// Load only the pinned 132 faces used by the independent named-frame
// controls. Missing families are evidence, never a request to the network.
import {strict as assert} from 'node:assert';
import {createHash} from 'node:crypto';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {pathToFileURL} from 'node:url';

export const hash=b=>createHash('sha256').update(b).digest('hex');
const cache=process.env.POSTEXT_NAMED_FONTS;
const dist=process.env.POSTEXT_LETTER_DIST;
assert(cache && dist,'provide POSTEXT_NAMED_FONTS and POSTEXT_LETTER_DIST');
export const load=name=>import(pathToFileURL(join(dist,name+'.js')));
export const p=await load('index');
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
const fonts=await load('shaping/index');
export const missing=new Set();
await fonts.measureWithFontFiles({onUnmeasuredFont:f=>missing.add(f)});
const pin=readFileSync(new URL('../baseline/composed/named.sha256',import.meta.url),'utf8');
const profile=readFileSync(new URL('../composed/named-faces.json',import.meta.url));
export const signature=hash(profile);
assert.ok(pin.split('\n').some(line=>line.trim().split(/\s+/).join(' ')===signature+' named-faces.json'));
const {version,faces}=JSON.parse(profile);
assert.equal(version,1);
assert.equal(faces.length,132);
for(const face of faces){
  const path=face.origin==='cli'?new URL('../../../packages/postext-cli/fonts/'+face.file,import.meta.url):join(cache,face.file);
  const bytes=readFileSync(path);
  assert.equal(bytes.length,face.bytes,face.file);
  assert.equal(hash(bytes),face.sha256,face.file);
  assert(fonts.noteMeasuredFace(face.family,face.weight,face.style,bytes),face.file);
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
