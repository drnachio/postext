// The 1.x tab contract uses the locale's decimal symbol with Western
// digits, even when the publication selects a different numbering system.
// Keep the exceptions in fixed-width records for allocation-free lookups.
import assert from 'node:assert/strict';
import {readFileSync,writeFileSync} from 'node:fs';
import {join} from 'node:path';

assert.equal(process.versions.cldr,'48.0');
const root=process.argv[2];
const tags=JSON.parse(readFileSync(join(root,'availableLocales.json'))).availableLocales.full;
const aliases=JSON.parse(readFileSync(join(root,'aliases.json'))).supplemental.metadata.alias.languageAlias;
const entries=new Map();
const key=(language,script='',region='')=>
  language.padEnd(3,'.')+script.toLowerCase().padEnd(4,'.')+region.toLowerCase().padEnd(3,'.');
function symbol(tag){
  const c=new Intl.NumberFormat(tag,{numberingSystem:'latn'}).formatToParts(1.5).find(p=>p.type==='decimal')?.value;
  assert.ok(c==='.'||c===',',tag);
  return c;
}
function lookup(language,script,region) {
  return entries.get(key(language,script,region))??entries.get(key(language,script))??
    entries.get(key(language,'',region))??entries.get(key(language))??'.';
}
const samples=new Set(tags);
for(const tag of tags) {
  const {language="und",script,region}=new Intl.Locale(tag);
  samples.add(language);
  if(script)samples.add(language+'-'+script);
  if(region)samples.add(language+'-'+region);
}
for(const a of Object.keys(aliases).filter(a=>/^[a-z]{2,3}$/.test(a))){
  const language=new Intl.Locale(a).language;
  samples.add(a);
  for(const tag of tags)if(tag.startsWith(language+'-'))samples.add(a+tag.slice(language.length));
}
const cases=[...samples].sort((a,b)=>a.split('-').length-b.split('-').length).map(tag=>{
  const [language,...tail]=tag.split('-');
  const script=tail.find(t=>t.length===4),region=tail.find(t=>t.length<4);
  const mark=symbol(tag);
  const k=key(language,script,region);
  assert.match(k,/^[a-z.]{7}[a-z0-9.]{3}$/);
  if(lookup(language,script,region)!==mark)entries.set(k,mark);
  return {tag,language,script,region,mark};
});
for(const {tag,language,script,region,mark} of cases)assert.equal(lookup(language,script,region),mark,tag);
const output=[...entries.keys()].sort().map(k=>k+entries.get(k)+'\n').join('');
const file=new URL('../crates/engine/data/decimals.txt',import.meta.url);
if(process.argv.includes('--write'))writeFileSync(file,output,{flag:'wx'});
else assert.equal(readFileSync(file,'utf8'),output);
console.log(cases.length,'locale checks,',entries.size,'exceptions');
