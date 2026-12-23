// Check the actual paper edge independently of the compositor's
// reported line bounds. Run on both existing 1.x hosts.
import assert from 'node:assert/strict';
import {mkdirSync,readFileSync,writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {renderToPdf} from '../../../packages/postext-pdf/dist/index.js';
import {p,missing,hash} from './faces.mjs';
import {callouts} from './side-columns.mjs';

const root=process.argv[2];
const face=new Uint8Array(readFileSync(new URL('../../../packages/postext-cli/fonts/OpenSans-400.ttf',import.meta.url)));
const date=new Date('2026-03-01T00:00:00Z');
const rows=[];
mkdirSync(root,{recursive:true});
for(const {key,config,markdown,at,insert} of callouts((row,at,insert)=>({...row,at,insert,inspectMixed:{}}))){
  const [,setting,role,story]=key.split('/');
  if(!['default','small','large','half'].includes(setting)||role!=='text'||story!=='split')continue;
  const texts=[markdown,markdown.slice(0,at)+insert+markdown.slice(at)];
  for(const [index,text] of texts.entries()){
    const doc=p.buildDocument({markdown:text,resources:[]},{...config,
      pdfGeneration:{conformance:['pdfa-2u','pdfua-1']}});
    const bytes=await renderToPdf(doc,{fontProvider:async()=>face.slice(),date});
    const name=setting+'-'+index;
    writeFileSync(join(root,name+'.pdf'),bytes);
    const lines=[];
    for(const [sheet,page] of doc.pages.entries())for(const [slot,c] of page.columns.entries()){
      for(const block of c.blocks)for(const l of block.lines){
        lines.push([sheet,slot,l.bbox.x,l.bbox.width,c.bbox.x,c.bbox.width,l.text]);
      }
    }
    const excess=lines.filter(([, ,x,w,c,m])=>x+w>c+m+0.5);
    rows.push({name,text,pages:doc.pages.length,lines:lines.length,excess,sha256:hash(bytes)});
  }
}
assert.equal(missing.size,0);
assert.equal(rows.length,8);
writeFileSync(join(root,'paper.json'),JSON.stringify(rows,null,2)+'\n');
console.log(rows.map(r=>[r.name,r.pages,r.excess.length]));
