// Compare the editable line at a point with the printed advances in
// the second frame of a split paragraph. Keep the 1.x inputs intact.
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
import {cases} from './splitwrap.mjs';

const root=new URL('../../../',import.meta.url);
const require=createRequire(new URL('packages/postext-cli/package.json',root));
const library=id=>import(pathToFileURL(require.resolve(id)).href);
const p=await library('postext'),fonts=await library('postext/shaping');
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
await fonts.measureWithFontFiles({});
fonts.noteMeasuredFace('EB Garamond',400,'normal',
  readFileSync(new URL('packages/postext-cli/fonts/EBGaramond-400.ttf',root)));

for(const input of cases().filter(r=>['end-mirrored','end-plain'].includes(r.key))){
  const mirrored=input.key==='end-mirrored',left=mirrored?768:764;
  for(const align of ['left','right','center']){
    for(const changed of [false,true]){
      const config=structuredClone(input.config);
      config.bodyText.textAlign=align;
      const markdown=changed?input.markdown.replace('water','café'):input.markdown;
      const doc=p.buildDocument({markdown,resources:[]},config);
      const key=input.key+'-'+align+'-'+(changed?'edited':'original');
      const items=p.documentDisplayList(doc)[0].items.filter(i=>i.kind==='text');
      const lines=items[1].lines.slice(0,5).map(l=>{
        const lo=Math.min(...l.runs.map(r=>r.x)),hi=Math.max(...l.runs.map(r=>r.x+r.width));
        return [l.runs.map(r=>r.text).join(''),lo,hi,l.baseline];
      });
      const points=[];
      for(let i=0;i<lines.length;i++){
        const [,lo,hi]=lines[i];
        const right=mirrored?i<4?1066:1224:1062;
        for(const y of [53,70,93].map(v=>v+42*i)){
          for(const x of [i===4&&!mirrored?612:left+6,lo+.01,lo+6,hi-6,hi-.01,right-6]){
            points.push([x,y]);
          }
        }
      }
      const caret=points.map(([x,y])=>p.caretAt(doc,0,x,y)?.offset??null);
      const row={key,markdown,resources:[],config,points,caret,lines};
      if(align==='left'&&changed){
        row.benchmark=6;
        if(mirrored){
          assert.deepEqual(points[6],[774,70]);
          assert.equal(caret[6],171);
          assert.equal(lines[0][0],'sun makes a long path');
          assert.ok(Math.abs(lines[0][1]-815.17)<1e-8);
          assert.ok(Math.abs(lines[0][2]-1066)<1e-8);
        }
      }
      console.log(JSON.stringify(row));
    }
  }
}
