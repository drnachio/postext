// Independently call the public slot validator. The optional warnings
// on the 1.x VDT are not the result of this operation.
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';
import {p} from './faces.mjs';

for(const line of readFileSync(0,'utf8').split('\n').filter(Boolean)){
  const {key,config,markdown,at,inspectMixed:{start,insert}}=JSON.parse(line);
  assert.equal(Buffer.byteLength(markdown.slice(0,at)),start);
  const control=[markdown,markdown.slice(0,at)+insert+markdown.slice(at)].map(text=>{
    const pages=p.composedPages(p.parseMarkdownWithIssues(text).blocks);
    return p.checkComposedSlots(pages,config).map(w=>[w.kind,w.sourceStart,w.sourceEnd]);
  });
  console.log(JSON.stringify({key,control}));
}
