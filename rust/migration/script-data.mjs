// Retain the likely scripts needed by the native locale matcher.
// The two inputs are the pinned Unicode CLDR JSON 48.0.0 supplemental
// files. The engine includes the result, never this maintenance tool.
import {readFileSync,writeFileSync} from 'node:fs';
import {join} from 'node:path';
import assert from 'node:assert/strict';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';

const dir=process.argv[2];
assert.equal(process.versions.cldr,'48.0');
const data=new URL('../crates/engine/data/',import.meta.url);
const read=name=>JSON.parse(readFileSync(join(dir,name+'.json'))).supplemental;
const likely=read('likelySubtags'),aliases=read('aliases').metadata.alias.languageAlias;
assert.equal(likely.version._cldrVersion,'48');
const keys=new Set([...Object.keys(likely.likelySubtags),...Object.keys(aliases)]);
const languages=[...keys].filter(k=>/^[a-z]{2,3}$/.test(k));
const regions=[...keys].filter(k=>/^[a-z]{2,3}-[A-Z]{2}$/.test(k));
// Include variant language spellings of every region-specific exception.
for(const lang of languages){
  const canonical=new Intl.Locale(lang).language;
  if(canonical!==lang) for(const k of regions.filter(k=>k.startsWith(canonical+'-')))
    keys.add(lang+k.slice(canonical.length));
}
const script=tag=>new Intl.Locale(tag).maximize().script?.toLowerCase()??'latn';
const tags=[...keys].filter(k=>/^[a-z]{2,3}(-[A-Z]{2})?$/.test(k));
const rows=[];
for(const tag of tags){
  const [language,region]=tag.split('-');
  const actual=script(tag);
  if(actual===(region?script(language):'latn'))continue;
  const row=language.padEnd(3,'.')+(region?.toLowerCase()??'..')+actual;
  assert.match(row,/^[.a-z]{5}[a-z]{4}$/);
  rows.push(row+'\n');
}
const check=(file,contents)=>{
  const path=new URL(file,data);
  if(process.argv.includes('--write'))writeFileSync(path,contents,{flag:'wx'});
  else assert.equal(readFileSync(path,'utf8'),contents,'review '+file+' differences before replacing the catalog');
};
check('scripts.txt',rows.sort().join(''));
const require=createRequire(new URL('../../packages/postext-cli/package.json',import.meta.url));
const p=await import(pathToFileURL(require.resolve('postext')).href);
const base=p.resolveCjkConfig(undefined,'en');
const regional={};
for(const [region,tag] of Object.entries({japan:'ja',taiwan:'zh-TW',hongkong:'zh-HK',korea:'ko'})){
  const c=p.resolveCjkConfig(undefined,tag);
  regional[region]=Object.fromEntries(Object.entries(c).filter(([k,v])=>JSON.stringify(base[k])!==JSON.stringify(v)));
}
check('cjk.json',JSON.stringify(regional,null,2)+'\n');
console.error({icu:process.versions.icu,cldr:process.versions.cldr,tags:tags.length,rows:rows.length});
if(process.argv.includes('--probe')){
  const explicit=Object.keys(likely.likelySubtags).filter(k=>/^und-[A-Z][a-z]{3}$/.test(k));
  for (const id of [...tags,...explicit])console.log(JSON.stringify({id,rtl:p.directionOf(id)==='rtl'}));
}
