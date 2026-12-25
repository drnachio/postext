// Give both trees of each case to the renderers of 1.x: the display list
// that the canvas follows, the HTML reader and the PDF writer.
//   node paint.mjs CASES REFERENCE NATIVE [KEY]
// Prints how many cases print the same, and the first difference of each
// family of cases with other output.
import {createReadStream,readFileSync} from 'node:fs';
import {createInterface} from 'node:readline';
process.env.POSTEXT_FACES='cli';
const {p,load}=await import('../openers/faces.mjs');
const {renderToPdf}=await import('../../../packages/postext-pdf/dist/index.js');
const {resolveAllConfig}=await load('pipeline/config');
await p.initMathEngine();
const cases=new Map(JSON.parse(readFileSync(process.argv[2],'utf8')).cases.map(c=>[c.key,c]));
const only=process.argv[5];
const fonts=new URL('../../../packages/postext-cli/fonts/',import.meta.url);
const fontProvider=async(family,weight,style)=>{
  const file=(/garamond/i.test(family)?'EBGaramond':'OpenSans')+'-'+(weight>=700?'700':weight>=600&&style!=='italic'?'600':'400')+(style==='italic'?'i':'')+'.ttf';
  return new Uint8Array(readFileSync(new URL(file,fonts)));
};
const document=(tree,{config})=>({...tree,config:resolveAllConfig(config),blocks:tree.pages.flatMap(g=>g.columns.flatMap(c=>c.blocks))});
// 1.x cuts a word where it may be divided and the native engine only where
// its look changes. Both paint the same, so a word of one look is one piece.
// Colours keep the case that the author wrote in 1.x.
// An element of a design whose text is empty prints nothing.
const hollow=x=>x?.kind==='text'&&Array.isArray(x.lines)&&x.lines.every(l=>l.text==='');
const font=v=>/^[^"]*\d(px) /.test(v)?v.replace('400 ','').replace(/\d+\.\d+px/,n=>+parseFloat(n).toFixed(3)+'px'):v;
function settle(v){
  if(Array.isArray(v))return v.filter(x=>!hollow(x)).map(settle);
  if(typeof v==='string')return /^#[0-9a-f]{6}$/i.test(v)?v.toLowerCase():font(v);
  if(!v||typeof v!=='object')return v;
  const out={};
  for(const [k,x] of Object.entries(v))out[k]=settle(x);
  if(!Array.isArray(out.segments)||out.order)return out;
  const parts=[];
  let last;
  for(const s of out.segments){
    const {text,width,...rest}=s,look=JSON.stringify(Object.entries(rest).sort());
    if(s.kind==='text'&&last===look){const p=parts.at(-1);p.text+=text;p.width+=width;}
    else parts.push({...s});
    last=s.kind==='text'?look:undefined;
  }
  out.segments=parts;
  return out;
}
const round=v=>typeof v==='number'?Math.round(v*20)/20:v;
// Names of blocks and the state of a build are not paint.
const quiet=new Set(['blockId','blockKey','key','block','id','containerId']);
function flat(v,path,out){
  if(v&&typeof v==='object'){
    for(const k of Object.keys(v))if(!quiet.has(k)&&v[k]!==undefined)flat(v[k],path+'.'+(Array.isArray(v)?'':k),out);
  }else out.push([path,round(v)]);
  return out;
}
function differs(a,b){
  const x=flat(a,'',[]),y=flat(b,'',[]);
  for(let i=0;i<Math.max(x.length,y.length);i++){
    const same=x[i]&&y[i]&&x[i][0]===y[i][0]&&(x[i][1]===y[i][1]||typeof x[i][1]==='number'&&Math.abs(x[i][1]-y[i][1])<=.06);
    if(!same)return JSON.stringify([x[i],y[i]]).slice(0,170);
  }
}
// The display list in the order of its places. What an item covers is the
// concern of `compare.py`, which reads the order of every design.
function placed(list){
  const at=i=>{const r=i.bbox??i.rect??{x:i.x1,y:i.y1};return `${i.kind}|${i.role??''}|${Math.round(r.y??0)}|${Math.round(r.x??0)}`;};
  const sort=items=>items.map(i=>[at(i),i]).sort((a,b)=>a[0]<b[0]?-1:a[0]>b[0]?1:0).map(e=>e[1]);
  return (list.pages??list).map(g=>({...g,items:sort(g.items)}));
}
const html=(doc,key)=>p.renderToHtml(doc).replace(/(id|href|data-[a-z-]+|aria-[a-z]+)="[^"]*"/g,'').replace(/-?\d+\.\d+/g,n=>Math.round(n*20)/20);
function apart(a,b){
  if(a===b)return;
  let i=0;while(a[i]===b[i])i++;
  return JSON.stringify([a.slice(Math.max(0,i-60),i+40),b.slice(Math.max(0,i-60),i+40)]);
}
async function print(doc){return Buffer.from(await renderToPdf(doc,{fontProvider,date:new Date(0)})).toString('latin1').length;}
const lines=f=>createInterface({input:createReadStream(f)})[Symbol.asyncIterator]();
const [one,two]=[lines(process.argv[3]),lines(process.argv[4])];
const count={cases:0,display:0,html:0,pdf:0},first={display:new Map,html:new Map,pdf:new Map};
const note=(what,key,text)=>{const f=key.split(/[/:\d]| - /)[0].slice(0,18);const m=first[what];m.has(f)?m.get(f)[0]++:m.set(f,[1,key,text]);};
for(;;){
  const [x,y]=[await one.next(),await two.next()];
  if(x.done||y.done)break;
  const a=JSON.parse(x.value),b=JSON.parse(y.value);
  if(only&&a.key!==only||!b.tree)continue;
  count.cases++;
  const at=cases.get(a.key),old=document(settle(a.tree),at),now=document(settle(b.tree),at);
  for(const [what,run] of [['display',d=>placed(p.documentDisplayList(d))],['html',d=>html(d)],['pdf',print]]){
    let want,got;
    try{want=await run(old);}catch{count[what]++;continue;}
    try{got=await run(now);}catch(e){note(what,a.key,'ERROR '+String(e.stack).slice(0,300));continue;}
    const d=what==='display'?differs(want,got):what==='html'?apart(want,got):Math.abs(want-got)>200?`${want} is now ${got}`:undefined;
    d?note(what,a.key,d):count[what]++;
  }
}
console.log(count);
for(const what of ['display','html','pdf']){
  console.log('\n'+what);
  for(const [f,[n,key,text]] of [...first[what]].sort((a,b)=>b[1][0]-a[1][0]).slice(0,+(process.env.N??25)))console.log(n,key,text);
}
