// Feed the original Canvas painter its exact 1.x blocks. Observe
// positions and styles at fillText. Separately ask the same build's
// shaper for each submitted string. No browser rasterizer is involved.
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {capture,p} from './capture.mjs';
import {fonts,manifest,missing,read} from './faces.mjs';

const {renderTextBlock}=await read('canvas-backend/headerFooter');
const {resolveFontForWasm}=await read('shaping/fontFileMeasure');
const {letterSpacingOf}=await read('canvas-backend/contextState');
const hb=await fonts.loadHarfBuzz();
const slots=new Map();
for(const [index,{family,weight,italic}] of manifest.entries()){
  const spec=resolveFontForWasm((italic?'italic ':'')+weight+' 16px '+family);
  assert(spec&&spec.faces.length===1,family);
  slots.set(spec.faces[0].fontId,index);
}
assert.equal(slots.size,manifest.length);

function recorder(){
  const ctx=new OffscreenCanvas(1,1).getContext('2d');
  ctx.textAlign='start';
  ctx.textBaseline='alphabetic';
  ctx.direction='ltr';
  const stack=[];
  let matrix=[1,0,0,1,0,0],out,probe;
  ctx.save=()=>{
    const {font,fillStyle,textAlign,textBaseline,direction,letterSpacing,wordSpacing,lang}=ctx;
    stack.push([matrix,{font,fillStyle,textAlign,textBaseline,direction,letterSpacing,wordSpacing,lang}]);
  };
  ctx.restore=()=>{
    const [m,attrs]=stack.pop();
    matrix=m;
    Object.assign(ctx,attrs);
  };
  ctx.translate=(x,y)=>{
    const [a,b,c,d,e,f]=matrix;
    matrix=[a,b,c,d,a*x+c*y+e,b*x+d*y+f];
  };
  ctx.rotate=angle=>{
    // A quarter turn is a signed axis permutation.
    assert.equal(Math.abs(angle),Math.PI/2);
    const [a,b,c,d,e,f]=matrix;
    matrix=angle<0?[-c,-d,a,b,e,f]:[c,d,-a,-b,e,f];
  };
  ctx.scale=(x,y)=>{
    const [a,b,c,d,e,f]=matrix;
    matrix=[a*x,b*x,c*y,d*y,e,f];
  };
  ctx.fillText=(text,x,y)=>{
    const [a,b,c,d,e,f]=matrix;
    const {font,fillStyle:color,direction,textAlign,textBaseline}=ctx;
    const tracking=letterSpacingOf(ctx);
    const rtl=direction==='rtl';
    assert(textAlign==='left'||(!rtl&&textAlign==='start'));
    assert.equal(textBaseline,'alphabetic');
    const transform=[a,b,c,d,a*x+c*y+e,b*x+d*y+f];
    if(!probe){out.push({text,transform,font,color,rtl,tracking});return}
    const {faces,px,langId}=resolveFontForWasm(font);
    assert.equal(faces.length,1);
    const {fontId,upem,featId}=faces[0];
    assert.equal(featId,0);
    assert.equal(langId,0);
    const face=slots.get(fontId);
    assert.notEqual(face,undefined);
    const glyphs=hb.shape({font:fontId,upem},text,{direction});
    out.push({text,transform,face,px,color,rtl,tracking,upem,glyphs});
  };
  return (groups,shape)=>{
    probe=shape;
    return groups.map(blocks=>blocks.map(block=>{
      out=[];
      renderTextBlock(ctx,block);
      assert.equal(stack.length,0);
      return out;
    }));
  };
}

const paint=recorder();
const source=readFileSync(join(process.argv[3],'typeset-results.jsonl'),'utf8').trimEnd().split('\n');
const cases=source.map(line=>{
  const {key,host,control}=JSON.parse(line);
  assert.equal(host,p.activeEngineKind());
  return {key,control};
});
capture('glyphs',cases,(_,row,time)=>{
  const groups=row.control.map(s=>[s.block,...s.rubies??[]]);
  const issued=time('commands',()=>paint(groups,false));
  const probes=time('shaped',()=>paint(groups,true));
  assert.deepEqual(issued.flat(2).map(i=>i.text),probes.flat(2).map(i=>i.text));
  return probes;
});
assert.deepEqual([...missing],[]);
