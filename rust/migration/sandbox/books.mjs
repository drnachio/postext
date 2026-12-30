// The books of the comparison, opened as the Sandbox opens them
// (presets/remote.ts, presets/bundle.ts and headless/layOutBundle.ts).
import {existsSync,readFileSync,readdirSync} from 'node:fs';
import {join} from 'node:path';
import {load} from './host.mjs';
import {root} from './modules.mjs';
import {made} from './made/books.mjs';
const {parseBundle}=await load('postext-sandbox','presets/bundle');
const {BUILTIN_PRESET_LOCALES,loadPostextGuide}=await load('postext-sandbox','presets/builtin');
const {withDefaultResourceTypes}=await load('postext-sandbox','context/defaultConfig');
const {putFontFile}=await load('postext-sandbox','storage/fontStorage');
const {setCustomFonts}=await load('postext-sandbox','controls/fonts/fontLoader');
const presets=join(root,'apps/web/public/presets');
const manifestOf=book=>JSON.parse(readFileSync(join(presets,book,'preset.json')));

/** Every edition: the public presets, the guide that the Sandbox opens first and the made books. */
export const editions=()=>[
  ...readdirSync(presets).sort().filter(b=>existsSync(join(presets,b,'preset.json'))).flatMap(book=>{const m=manifestOf(book);return (m.locales??[m.locale]).map(l=>`${book}.${l}`);}),
  ...BUILTIN_PRESET_LOCALES.map(l=>`postext-guide.${l}`),
  ...Object.keys(made).map(n=>`made-${n}.en`),
];

export async function open(edition){
  const dot=edition.indexOf('.'),book=edition.slice(0,dot),locale=edition.slice(dot+1);
  const bytes=b=>b.buffer.slice(b.byteOffset,b.byteOffset+b.length);
  let loaded;
  if(book==='postext-guide')loaded=await loadPostextGuide(locale);
  else{
    const own=book.startsWith('made-')?made[book.slice(5)]():null;
    const read=async f=>bytes(own?own.files[f]??readFileSync(join(root,'packages/postext-cli',f)):readFileSync(join(presets,book,f)));
    loaded=await parseBundle(own?own.manifest:manifestOf(book),read,{locale,summary:{id:book,name:book,source:'public',available:true}});
  }
  for(const f of loaded.fonts)await putFontFile(f);
  const config=withDefaultResourceTypes(loaded.config,locale);
  setCustomFonts(config.customFonts,{newBook:true});
  // The time of opening is in each resource, and so in the documents.
  const resources=loaded.resources.map(r=>({...r,createdAt:0,updatedAt:0}));
  return {...loaded,config,resources,locale};
}
