// Pin ICU's CLDR region names as data, outside of the Rust build.
// Review new editions explicitly when changing Node or ICU.
import {readFileSync,writeFileSync} from 'node:fs';
import {strict as assert} from 'node:assert';
const data=new URL('../crates/engine/data/',import.meta.url);
const tags=Object.keys(JSON.parse(readFileSync(new URL('resource-types.json',data)))).filter(k=>k!=='colorPalette');
const names=new Intl.DisplayNames(['en'],{type:'region',fallback:'none'});
const codes=[];
for(let a=65;a<=90;a++)for(let b=65;b<=90;b++){
  const code=String.fromCharCode(a,b);
  if(names.of(code))codes.push(code);
}
const rows=[['iso',...codes]];
for(const lang of Intl.DisplayNames.supportedLocalesOf(tags)){
  const regions=new Intl.DisplayNames([lang],{type:'region'});
  rows.push([lang.toLowerCase(),...codes.map(code=>regions.of(code))]);
}
const content=rows.map(row=>row.join('\t')+'\n').join('');
const file=new URL('regions.tsv',data);
if(process.argv[2]==='--write')writeFileSync(file,content,{flag:'wx'});
else assert.equal(readFileSync(file,'utf8'),content,'review region name changes before replacing the catalog');
console.log({icu:process.versions.icu,cldr:process.versions.cldr,regions:codes.length,locales:rows.length-1});
