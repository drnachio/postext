// Read the actual legacy line boxes. The two backends must agree before
// any session module is loaded. A destination must always be new.
import {strict as assert} from 'node:assert';
import {readFileSync,writeFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
import {jpFace,readingInputs} from './reading-inputs.mjs';

const require=createRequire(new URL('../../../packages/postext-cli/package.json',import.meta.url));
const p=await import(pathToFileURL(require.resolve('postext')));
const shape=await import(pathToFileURL(require.resolve('postext/shaping')));
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
await shape.measureWithFontFiles({});
const face=new Uint8Array(readFileSync(jpFace));
for(const family of ['Noto Serif JP','EB Garamond','Open Sans','serif','monospace']){
  for(const weight of [400,600,700])for(const style of ['normal','italic'])
    shape.noteMeasuredFace(family,weight,style,face);
}
let count=0;
const rows=readingInputs(readFileSync).map(({key,markdown,config})=>{
  const doc=p.buildDocument({markdown},config);
  const pages=doc.pages.length;
  const lines=doc.blocks.flatMap(b=>b.lines.map(l=>{
    const notes=[];
    let x=0;
    for(const s of l.segments??[]){
      const r=s.ruby;
      if(r){
        const parts=r.runs.map(t=>[t.text,t.dx,t.dy,!!t.upright,pairSize(t.fontString)]);
        notes.push([s.text,r.text,r.position,r.id,!!r.group,!!r.jukugo,
          x,s.width,r.baseWidth,r.rtWidth,parts]);
        count++;
      }
      x+=s.width;
    }
    return [b.pageIndex,l.text,notes];
  }));
  return JSON.stringify({key,pages,lines});
});
function pairSize(font){
  const m=font.match(/\b([\d.]+)px\b/);
  assert.ok(m,font);
  return Number(m[1]);
}
writeFileSync(process.argv[2],rows.join('\n')+'\n',{flag:'wx'});
console.log(process.env.POSTEXT_ENGINE,rows.length,'documents',count,'readings');
