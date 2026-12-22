// Paths for original ink rectangles, before a search for balloon
// placement. No font generation, DOM or canvas in the timed operations.
import {strict as assert} from 'node:assert';
import {pathToFileURL} from 'node:url';
import {join} from 'node:path';
import {capture,p} from './capture.mjs';

const root=process.env.POSTEXT_LETTER_DIST;
assert(root,'set POSTEXT_LETTER_DIST to a fresh tsc output directory');
const read=name=>import(pathToFileURL(join(root,name+'.js')));
const engine=await read('knuthPlass/wasm/engine');
assert.equal(engine.activeEngineKind(),p.activeEngineKind());
const {presetLetteringStyles}=await read('comics/lettering/presets');
const {buildBody,buildTail,buildNeck,dashOf,translateBody,tailLength}=await read('comics/lettering/shapes');
const {pathData}=await read('comics/lettering/geom');

const shapes=['oval','rectangle','rounded','none','cloud','burst','wavy','electric'];
const presets=['speech','thought','whisper','shout','radio','inner','caption','note','sfx'];
const languages=['en','es','ja','zh-Hans','de','ko','ar','he','fa','uk','fr','zh-Hant'];
const examples=languages.map((locale,i)=>({
  key:'preset/'+locale,locale,fontSizePx:[8,11.25,12,16,19.5,24][i%6],
  ...(i%3===0?{fontFamily:'Ink',sfxFontFamily:'Impact Face',lineHeight:1.75}:{}),
}));
capture('presets',examples,(_,row,time)=>time('preset',()=>presetLetteringStyles(row)));

function* cases(){
  for(const [i,input] of examples.entries()){
    const defaults=presetLetteringStyles(input);
    for(const [j,shape] of shapes.entries()){
      const id=presets[(i+j)%presets.length];
      const em=input.fontSizePx;
      const style={...defaults[id],shape};
      if(i%2===0)Object.assign(style,{
        wobble:0.065,roundness:[2,2.4,3.8,1.8][(i+j)%4],halo:0.4*em,
        radius:em*0.4,tailReach:0.7,tailGap:em*0.33,dash:[0.5,3,2,4.25],
      });
      if(i%3===0)Object.assign(style,{burstPoints:12.5,burstDepth:em*0.9});
      if(i%3===1)Object.assign(style,{burstDepthRatio:0.33});
      const ink=Array.from({length:1+(i%5)},(_,n)=>{
        const advance=em*(1.125+((i*3+n*5)%9));
        const first=-12.375+n*1.25*em;
        const second=9.625-advance/2;
        return i%4===2||i%4===3?
          {x:first,y:second,width:em*0.91,height:advance}:
          {x:second,y:first,width:advance,height:em*0.91};
      });
      const dx=i%2?-17*em:18.75*em;
      const dy=j%3===1?4.7*em:-10.875*em;
      yield {key:shape+'/'+i,seed:'Ada 🌘 星/'+i+'/'+shape,em,ink,style,dx,dy};
    }
  }
}

capture('balloons',cases(),(_,row,time)=>{
  const {style,em,ink,seed,dx,dy}=row;
  const body=time('body',()=>buildBody(ink,em,style,seed));
  const moved=time('move',()=>translateBody(body,dx,dy));
  const {x,y}=body.centre;
  const strokeWidth=style.strokeWidth;
  const targets=[
    ['curved',{x:x+16*em,y:y+11*em},{bend:-1}],
    ['curved',{x:x-14*em,y:y+13*em},{bend:1,face:{x:x-14.9*em,y:y+11.1*em,width:3*em,height:3*em}}],
    ['wedge',{x:x+dx,y:y+dy},{offPanel:true}],
    ['zigzag',{x:x+4.25*em,y:y-12*em},{}],
    ['bubbles',{x:x+13*em,y:y+0.3*em},{}],
    ['curved',{x,y},{}],
    ['wedge',{x:x+0.15*em,y:y+0.08*em},{}],
    ['none',{x:x+dx,y:y+dy},{}],
  ];
  const tails=time('tails',()=>targets.map(([tail,target,options])=>
    buildTail(body,target,{...style,tail},{strokeWidth,...options})??null));
  const neck=time('neck',()=>buildNeck(body,moved,strokeWidth));
  const lengths=Array.from({length:10},(_,i)=>tailLength(em*[0,0.2,0.35,1,1.25,2.5,3,8,11,30][i],em,style,i%2===1));
  const paths=[body.cmds,moved.cmds,neck,...tails.flatMap(t=>t?[t.cmds,t.body??[]]:[])];
  const svg=time('paths',()=>paths.map(pathData));
  return {body,moved,tails,neck,lengths,dash:dashOf(style)??null,svg};
});
