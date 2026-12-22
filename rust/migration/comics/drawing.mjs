// Compare the actual 1.x Canvas paint order with the page-faithful
// display items. Register image handles only. No pixels are decoded.
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';
import {capture} from './capture.mjs';
import {read,missing} from './faces.mjs';

const p=await read('index');
const {renderComicPage}=await read('canvas-backend/comic');
const {registerResourceImage,clearResourceImages}=await read('canvas-backend/renderResourceBlock/images');
const {comicPanelItems,comicLetteringItems}=await read('paint/displayList/comic');
const {letterSpacingOf}=await read('canvas-backend/contextState');
const {resolveFontForWasm}=await read('shaping/fontFileMeasure');
const identity=[1,0,0,1,0,0];
const colour=s=>s.toLowerCase();
function observe(comic){
  const ctx=new OffscreenCanvas(1,1).getContext('2d');
  ctx.textAlign='start';
  ctx.textBaseline='alphabetic';
  ctx.direction='ltr';
  const stack=[],out=[];
  let shape=[],dash=[],turn=identity,local=identity;
  ctx.save=()=>{
    const {font,fillStyle,strokeStyle,lineWidth,lineJoin,lineCap,textAlign,textBaseline,direction,letterSpacing,wordSpacing,lang}=ctx;
    stack.push([turn,local,dash,{font,fillStyle,strokeStyle,lineWidth,lineJoin,lineCap,textAlign,textBaseline,direction,letterSpacing,wordSpacing,lang}]);
  };
  ctx.restore=()=>{
    const [outer,m,pattern,attrs]=stack.pop();
    turn=outer;
    local=m;
    dash=pattern;
    Object.assign(ctx,attrs);
  };
  const at=(x,y)=>{
    const [a,b,c,d,e,f]=local;
    return [a,b,c,d,a*x+c*y+e,b*x+d*y+f];
  };
  ctx.transform=(...m)=>{
    assert.deepEqual(local,identity);
    assert.deepEqual(turn,identity);
    turn=m;
  };
  ctx.translate=(x,y)=>{local=at(x,y)};
  ctx.rotate=angle=>{
    assert.equal(Math.abs(angle),Math.PI/2);
    const [a,b,c,d,e,f]=local;
    local=angle<0?[-c,-d,a,b,e,f]:[c,d,-a,-b,e,f];
  };
  ctx.scale=(x,y)=>{
    const [a,b,c,d,e,f]=local;
    local=[a*x,b*x,c*y,d*y,e,f];
  };
  ctx.beginPath=()=>{shape=[]};
  for(const [name,op] of [['moveTo','M'],['lineTo','L'],['bezierCurveTo','C'],['closePath','Z'],['arcTo','A']]){
    ctx[name]=(...points)=>{shape.push([op,...points])};
  }
  ctx.clip=()=>out.push(['clip',shape]);
  ctx.fillRect=(...xy)=>out.push(['ground',colour(ctx.fillStyle),...xy]);
  ctx.setLineDash=values=>{dash=values};
  ctx.stroke=()=>out.push(['stroke',colour(ctx.strokeStyle),ctx.lineWidth,dash,turn,shape]);
  ctx.fill=()=>out.push(['fill',colour(ctx.fillStyle),turn,shape]);
  ctx.drawImage=(image,x,y,w,h)=>out.push(['image',image.id,at(x,y),w,h]);
  function text(kind,value,x,y){
    const {faces,px}=resolveFontForWasm(ctx.font);
    assert.equal(faces.length,1);
    const {direction}=ctx;
    const c=colour(kind==='halo'?ctx.strokeStyle:ctx.fillStyle);
    out.push([kind,value,turn,at(x,y),px,c,direction==='rtl',letterSpacingOf(ctx),kind==='halo'?ctx.lineWidth:0]);
  }
  ctx.strokeText=(...args)=>text('halo',...args);
  ctx.fillText=(...args)=>text('text',...args);
  clearResourceImages();
  for(const panel of comic.panels)for(const picture of [panel.art,panel.pop]){
    if(picture)registerResourceImage(picture.fileId,{id:picture.fileId},{vector:false});
  }
  renderComicPage(ctx,comic);
  assert.equal(stack.length,0);
  clearResourceImages();
  return out;
}

function extra(sample){
  const ground={hex:'#f9edda',model:'hex'};
  const config={...sample.config,comics:{...sample.config.comics,
    panel:{borderStyle:'rough',background:ground,borderColor:{hex:'#183757',model:'hex'}},
    balloonStyles:[{id:'thought',double:true,shape:'wavy',fill:ground}],
  }};
  const markdown='At sea.\n\n:::page{split="45~55 | 55~45"}\n::panel{#sky art=tower mirror pop=tower}\nAlex{style=thought}: Cloudy.\n::panel{art=tower}\nAlex: Calm.\nAlex: At last.\n:::';
  return {key:'draw/rough',markdown,config,resources:sample.resources};
}
const rows=process.argv.slice(3).filter(arg=>arg.endsWith('.jsonl'))
  .flatMap(file=>readFileSync(file,'utf8').trimEnd().split('\n').map(line=>JSON.parse(line)));
rows.push(extra(rows[0]));
capture('drawing',rows,(_,row,time)=>{
  const {markdown,resources,config,key}=row;
  const book=p.buildDocument({markdown,resources},config);
  assert(book.converged,key);
  const pages=book.pages.filter(page=>page.comic);
  assert(pages.length>0,key);
  const run=()=>pages.map(({comic})=>[...comicPanelItems(comic),...comicLetteringItems(comic,comic.id)]);
  const a=run(),b=time('display',run);
  assert.deepEqual(a,b,key);
  const control=pages.map(({comic,index})=>({index,ops:observe(comic)}));
  assert.deepEqual([...missing],[],key);
  return control;
});
