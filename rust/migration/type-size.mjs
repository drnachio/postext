// Produce the shared physical type specimen and its 1.x reference PDFs.
// Run once per 1.x host. Timing uses the separate retained book examples.
import assert from 'node:assert/strict';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

const require = createRequire(new URL('../../packages/postext-cli/package.json',import.meta.url));
const load = name => import(pathToFileURL(require.resolve(name)).href);
const p = await load('postext');
const shaping = await load('postext/shaping');
const pdf = await load('postext-pdf');
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
await shaping.measureWithFontFiles({});
const face = new Uint8Array(readFileSync(new URL('../../apps/web/public/fonts/Lora-Regular.ttf',import.meta.url)));
shaping.noteMeasuredFace('Lora',400,'normal',face);
const input = JSON.parse(readFileSync(new URL('type-size.json',import.meta.url),'utf8'));
const out = process.argv[2];
mkdirSync(out);
const pt = value => ({value,unit:'pt'});
const {sizes,identifier,markdown,title} = input;
const paragraphStyles = sizes.map((v,i)=>({...input.config.bodyText,id:'size'+i,name:'size'+i,fontSize:pt(v),lineHeight:pt(Math.ceil(v*1.5))}));
const config = {...input.config,paragraphStyles};
for(const dpi of input.dpi){
  const doc = p.buildDocument({markdown,metadata:{title,identifier}},{...config,page:{...config.page,dpi}});
  const bytes = await pdf.renderToPdf(doc,{fontProvider:async()=>face.slice(),date:new Date(input.date)});
  writeFileSync(join(out,dpi+'.pdf'),bytes);
}
console.log(p.activeEngineKind(),input.dpi.length,'densities,',sizes.length,'physical sizes');
