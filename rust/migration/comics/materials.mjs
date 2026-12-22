// Test-only adapter for the repository's own cookbook declarations.
// Only load names from the fixed corpus. These are trusted JS tests.
// Never pass user books or downloaded recipe code to this loader.
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';
import {Script} from 'node:vm';
import {scripts} from './corpus.mjs';

const book=new URL('../../../apps/web/public/presets/pepper-carrot/',import.meta.url);
const preset=JSON.parse(readFileSync(new URL('preset.json',book),'utf8'));

function picture(p,path,id,fileId,m) {
  const size=p.bitmapSize(readFileSync(path));
  assert(size, fileId);
  const width=m.width || size.width;
  const height=m.height || size.height;
  assert(width>0&&height>0, fileId);
  return {
    id, kind:'bitmap', typeId:m.typeId??'figure', createdAt:0, updatedAt:0,
    bitmap:{fileId, width, height, format:fileId.endsWith('.png')?'png':'jpeg'},
    altText:m.altText??m.alt, safeArea:m.safeArea, anchors:m.anchors, faces:m.faces, avoid:m.avoid, crop:m.crop,
  };
}

function episode(p,language) {
  const edition=preset.localized[language]??{};
  const resources=preset.resources.map(r=>{
    const local=edition.resources?.find(m=>m.id===r.id);
    return picture(p,new URL(r.file,book),r.id,r.file.split('/').pop(),{...r,...local});
  });
  return {config:{...preset.config,...edition.config},resources};
}

// Read design constants through ART and ALT only. Stop before any font,
// image or network loader. The script context is for isolation of names.
function recipe(p,name,lang) {
  assert(scripts.includes(name)&&/^[a-z]{2}$/.test(lang));
  const root=new URL("../../../cookbook/",import.meta.url);
  const core=readFileSync(new URL("_kit/core.js",root),"utf8");
  const dir=new URL(name+"/",root);
  const src=readFileSync(new URL("script.js",dir),"utf8");
  const start=src.indexOf('const LANG');
  const art=src.indexOf('const ART =');
  const tail=src.slice(art).search(/^const (?:FONTS|text|faces|footerText|panels)\b/m);
  if(start<0||art<=start||tail<0)throw new Error(name);
  const code=src.slice(start,art+tail).replace(/const LANG = '[^']+';/,'const LANG = '+JSON.stringify(lang)+';');
  const data=new Script(core+'\n'+code+'\n;({config,ART,alt:typeof ALT==="undefined"?{}:ALT})',{filename:name}).runInNewContext({
    defaultComicFont:p.defaultComicFont, defaultComicSfxFont:p.defaultComicSfxFont,
  },{timeout:1000,contextCodeGeneration:{strings:false,wasm:false}});
  const meta=JSON.parse(JSON.stringify(data));
  const resources=[];
  for(const [,id,file] of src.matchAll(/(?:comicPanel|panel)\(['"]([\w-]+)['"],\s*asset\(['"]([\w.-]+)['"]\)/g)) {
    const m=meta.ART[id];
    assert(m,name+' '+id);
    resources.push(picture(p,new URL('assets/'+file,dir),id,file,{...m,alt:meta.alt[id]??m.alt}));
  }
  assert.equal(resources.length,Object.keys(meta.ART).length,name);
  return {config:meta.config,resources};
}

export function materials(p,key) {
  const [chapter,file]=key.split('/');
  if(chapter==='case')return {config:{},resources:[]};
  if(chapter==='episode')return episode(p,file);
  return recipe(p,chapter,file.split('.')[1]);
}
