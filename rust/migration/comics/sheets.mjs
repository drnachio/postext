// Work from chapter source and local picture metadata each time.
// Preserve per-panel references, halves and joined views separately.
import {p,capture} from './capture.mjs';
import {host,plates,plateControl} from './art.mjs';

const records=[...plates(p)];
const scripts=text=>p.parseMarkdown(text).flatMap(b=>b.comic?[{
  ...b.comic,panels:b.comic.panels.map(panel=>({...panel,items:[]})),
}]:[]);
const has=(text,predicate)=>scripts(text).some(predicate);

function papers(v) {
  const page={width:v.trimBox.width+2*v.trimBox.x,height:v.trimBox.height+2*v.trimBox.y,index:v.index};
  const left={page,trimBox:v.trimBox,contentBox:v.contentBox,bleedBox:v.bleedBox,mirrorMargins:true};
  const shift=(r,dx,dy)=>({...r,x:r.x+dx,y:r.y+dy});
  const right={page:{...page,index:v.index+1,width:page.width+14.5},mirrorMargins:false,
    trimBox:shift(v.trimBox,7.25,2.25),contentBox:shift(v.contentBox,3.75,1.25),bleedBox:shift(v.bleedBox,7.25,2.25)};
  return {left,right};
}

const spreads=records.filter(r=>has(r.text,p.isComicSpread)||r.key.startsWith('drawing/')&&has(r.text,s=>s.kind==='page'));
capture('spreads',spreads,(p,{key,text,settings,resources,views},time)=>{
  const files=new Map(resources.map(r=>[r.id,r]));
  // The six drawings include pages with multiple clipping and inset cases.
  // A page can be previewed as a spread independently of its default placement.
  const source=scripts(text).filter(s=>key.startsWith('drawing/')?s.kind==='page':p.isComicSpread(s));
  const jobs=views.map(v=>({...papers(v),sourceOffset:v.sourceOffset,resources:files,resolved:host(p,settings,v)}));
  const pages=time('spread',()=>jobs.map(ctx=>source.map(s=>p.layoutComicSpread(s,ctx))));
  const joined=time('join',()=>pages.map(group=>group.map(pair=>p.joinComicSpread(...pair))));
  return pages.map((group,i)=>group.map((pair,j)=>({
    halves:pair.map(comic=>({comic,warnings:p.comicPageLayoutWarnings(comic),
      continues:comic.panels.map(panel=>p.comicPanelContinues(comic,panel))})),
    partner:p.isComicSpreadPartner(...pair),joined:joined[i][j],
  })));
});

const flows=[undefined,{writingMode:'horizontal-tb',direction:'rtl',mirror:{originX:510.25}},
  {writingMode:'vertical-rl',rotation:{direction:'cw',originX:510.25,originY:1.75,width:650,height:510.25}}];
capture('transfers',records.filter(r=>has(r.text,s=>s.kind==='strip')),(p,{text,settings,resources,views},time)=>{
  const files=new Map(resources.map(r=>[r.id,r]));
  const source=scripts(text).filter(s=>s.kind==='strip');
  const resolved=host(p,settings,views[0]);
  const local=source.map(s=>p.layoutComicStrip(s,{resolved,width:374.5,height:102.25,resources:files,pageIndex:6}));
  const bbox={x:22.25,y:13.375,width:374.5,height:102.25};
  return time('translate',()=>local.map(strip=>flows.map(flow=>
    p.comicBlockOnSheet({flow},{bbox,comic:{...strip}}))));
});

function paths(p,entry,time) {
  const views=plateControl(p,entry,(_,f)=>f());
  const panels=views.flatMap(view=>view.flatMap(({comic})=>comic.panels));
  const outlines=time('outlines',()=>panels.map(panel=>({
    shape:p.comicPanelPathData(panel),border:p.comicBorderPathData(panel),
  })));
  const svg=time('svg',()=>panels.map((panel,i)=>{
    const common={clipId:'clip-'+i,href:a=>'art/'+a.fileId+'?view=1&page=2',label:panel.altText};
    return [
      p.comicPanelSvg(panel,{...common,className:'panel'}),
      p.comicPanelSvg(panel,{...common,standalone:{width:350},artStyle:()=> 'opacity:0.75'}),
      p.comicPanelSvg(panel,{clipId:'x-'+i,href:()=>undefined,pop:false,border:false,standalone:{}}),
    ];
  }));
  return {outlines,svg};
}

capture('outlines',records,paths);

// Rough strokes are rare in the cookbook. Apply them to a representative
// selection of real and synthetic panels, with a nonzero chapter offset.
const strokes=records.filter(r=>r.key.startsWith('drawing/')||r.key.endsWith('/content.en.md')||r.key==='episode/en');
capture('strokes',strokes,(p,entry,time)=>{
  const views=plateControl(p,entry,(_,f)=>f());
  const panels=views.flatMap(view=>view.flatMap(({comic})=>comic.panels)).map((c,i)=>({
    ...c,id:i%3===0?'桟橋🌘':c.id,border:{...c.border,style:'rough',width:[.35,1.75,4.5][i%3]},
  }));
  const points=time('strokes',()=>panels.map(panel=>p.comicRoughBorder(panel)));
  const paths=panels.map(panel=>p.comicBorderPathData(panel));
  return {points,paths};
});
