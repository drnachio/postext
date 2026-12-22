// Project only source geometry. Drawing, image decoding and text shaping
// are deliberately outside these controls.
import {materials} from './materials.mjs';
import {sources,frame,bleedBox} from './corpus.mjs';

const rect=(x,y,width,height)=>({x,y,width,height});
const pt=value=>({value,unit:'pt'});
const mm=value=>({value,unit:'mm'});
const px=value=>({value,unit:'px'});
const trim=rect(0,0,520,672);
const marks=[{id:'a',x:.1,y:.3},{id:'b',x:.6,y:.7},{id:'c',x:.6000000011,y:.7},
  {id:'d',x:-.25,y:1.04},{id:'e',x:.0999999999,y:.3}];
const regions=[rect(0,0,1,1),rect(.3,.4,.05,.1),rect(.6,.6,-.1,-.4)];
export function* crops() {
  let index=0;
  for(const [width,height] of [[1200,480],[600,900],[0,0],[1,1]]) {
    for(const cell of [frame,rect(-2,3,200,40),rect(11.25,8.75,0,0)]) {
      for(const safeArea of [undefined,rect(.1,.3,.5,.4),rect(-.15,.22,1.4,.15),rect(.2,.1,.015,.85),rect(.03,.04,.94,.88)]) {
        for(const crop of [undefined,rect(.12,.08,.51,.71),rect(.4,.1,.85,.67)]) {
          for(const [fit,mirrored,focus] of [['contain',false],['cover',true],['cover',false,{x:.21,y:.67}],['cover',true,{x:1.01,y:-.04}]]) {
            yield {key:'crop/'+(++index),input:{width,height,cell,safeArea,crop,fit,mirrored,focus},marks,regions};
          }
        }
      }
    }
  }
}

export function cropControl(p,{input:q,marks,regions},time) {
  const crop=time('crop',()=>p.comicArtCrop(q));
  const range=p.comicCropFeasibleRange(q.width,q.height,q.safeArea);
  const art={box:crop.box,mirrored:q.mirrored};
  const points=marks.map(({x,y})=>p.comicArtPointToPage(art,x,y));
  const boxes=regions.map(r=>p.comicArtRectToPage(art,r));
  const outside=p.anchorsOutsideSafeArea(marks,q.safeArea).map(a=>a.id);
  return {crop,range,points,boxes,outside};
}

const split='40~55 | 60~45 [30 / *]';
const widths=[undefined,'0','50%',' .62 % ','0%','400 %','3pt',' .4in','110px','7.0','-3mm','1.75 cm','7.','22PX','1em','1e2%'];
const aspects=[undefined,'1',' .7:2.5 ',' 4 / 3','1/0','-1.0','3%','0','.2','2e-2','1:2:3','2.','5:8','-.3','3,2','.5/.8'];
const paddings=[undefined,'0',' 0 12%','3%, 2.5pt, 1mm','-18% 0. 4% 1in','-2','42px','a b','0,0,0,0,0','8 0 0 0','70% 5%','120%', '1.2cm','3pt 1in','3cm,4%','1.3mm .2% .2pt 2mm'];
export function* sizes() {
  for(const [i,width] of widths.entries()) {
    const attrs={width,aspect:aspects[i],height:widths[(i+7)%widths.length],
      align:['start',' end ','left','CENTER'][i%4],placement:['top','auto',' bottom ','here','no'][i%5],
      span:i%2?'PAGE':'column',id:'  strip '+i+'  ',caption:i%2?' Scene '+i:'  ',type:i%2?'':'figure'};
    yield {key:'size/'+i,attrs,split:i%3===0?split:i%3===1?'* / * / *':'* | * | * | *',
      pad:paddings[i],box:frame,views:[[30.125,72,false,500],[280.5,150,true,118],[.5,300,false,0],[1080,96,false,1000]]};
  }
}
export function sizeControl(p,{attrs,split,pad,box,views},time){
  const source={attrs,splitParse:p.parseComicSplit(split)};
  return time('measure',()=>{
    const placement=p.comicStripPlacement(attrs);
    const grid=p.comicSplitGrid(source.splitParse.tree);
    const aspect=p.comicStripAspect(source);
    return {placement,grid,aspect,views:views.map(([measure,dpi,vertical,max])=>{
      const width=p.comicStripWidth(placement,measure,dpi);
      const offset=p.comicStripOffset(placement.align,measure,width);
      const extent=p.comicStripExtent(source,width,dpi,vertical,max);
      const padding=p.comicPanelPadding(pad,box,vertical?'rtl':'ltr',dpi);
      return {width,offset,extent,padding};
    })};
  });
}

// Preserve each authored chapter and the consumed resource metadata.
// Two page shapes exercise physical and viewer coordinates.
const extras=[
  ':::page{split="45~55 | 55~45" dir=rtl gutter="3pt 1mm" bleed}\n::panel{#front art=poster pad="2% 5pt" mirror=false bleed="top start"}\n::panel{#ring art=vector inset="15 20 24 48" pad="2px"}\n::panel{#ring art=svg-empty inset="0 .5 .4 .4" layer=9}\n::panel{#front pop=vector fit=contain border=none bg=spot}\n:::',
  ':::page{split="* / [* | *]" style=round direction=ltr}\n::panel{inset="1 2 3 4"}\n::panel{art=svg-empty bleed=none bg=transparent}\n::panel{art=poster inset="bad"}\n::panel{id="sp ace" art=vector pop=poster bg=#fed focus="-1 .2"}\n:::',
  ':::page{spread=none split="50|50"}\n::panel{art=poster bleed bg=#a1b2c3dd border=0.25in}\n::panel{art=vector fit=cover border=2cm mirror pad="0 14%" bleed=none}\n::panel{art=absent}\n:::',
  ':::strip{width=78% aspect=9:4 height=1.5in span=page placement=auto align=end caption="On the way."}\n::panel{art=poster bg=none bleed=all}\n::panel{art=vector pop=vector focus="30 50"}\n:::',
  ':::page{direction=rtl gutter="3mm" split="* | *"}\n::panel{art=poster mirror at="50 80" fit=contain}\n::panel{art=vector pop=poster bg=spot}\n:::',
  ':::page{split="* / *" dir=LTR}\n::panel{art=absent}\n::panel{art=poster fit=cover mirror=no style=unknown}\n:::',
];
const drawings=[
  {id:'poster',kind:'bitmap',altText:'A train',bitmap:{fileId:'a.png',width:670,height:1040,format:'png'},
    safeArea:rect(.1,.05,.8,.78),crop:rect(.12,.06,.57,.84)},
  {id:'vector',kind:'svg',svg:{fileId:'b.svg',width:400,height:120,pdfFileId:'b.pdf'},safeArea:rect(.04,.2,.91,.46)},
  {id:'svg-empty',kind:'svg',svg:{fileId:'c.svg'}},
];
function* examples(p){
  for(const doc of sources())yield {...doc,...materials(p,doc.key)};
  for(const [i,text] of extras.entries()){
    const locale=['zh-Hant','ja','ar','en','ja','en'][i];
    const comics={artDirection:i%2?'ltr':'rtl',mirrorArt:true,readingDirection:i===1?'ltr':'auto',
      panel:{borderRadius:pt(3),borderStyle:'dashed',borderColor:{hex:'#302010'},fit:'cover'},
      panelStyles:[{id:'round',borderRadius:mm(43),background:{hex:'#68ace0'},fit:'contain',bleed:true}],
      frame:{margins:{left:mm(6),right:mm(15),top:mm(4),bottom:mm(11),mirror:true}}};
    yield {key:'drawing/'+i,text,resources:drawings,config:{comics,locale,colorPalette:[{id:'spot',value:{hex:'#403122'}}]}};
  }
}
export function* plates(p){
  for(const {key,text,config,resources} of examples(p)){
    const locale=config.locale??'en';
    const direction=config.direction??(/^(ar|he)(-|$)/.test(locale)?'rtl':'ltr');
    const writingMode=config.layout?.writingMode??'horizontal-tb';
    const {colorPalette=[],comics={}}=config;
    const viewerLeaf={width:mm(145),height:mm(210),fitWidth:385.5,fitHeight:535.75,
      margins:{left:mm(12),right:pt(30),top:mm(13),bottom:px(21.75)}};
    const views=[
      {trimBox:trim,bleedBox,contentBox:frame,dpi:config.page?.dpi??144,mirrorMargins:true,sourceOffset:0,index:3},
      {trimBox:rect(6,7,468.25,562.75),bleedBox,contentBox:frame,dpi:102,viewerLeaf,sourceOffset:557,index:4},
    ];
    yield {key,text,resources,views,settings:{locale,direction,writingMode,comics,colorPalette}};
  }
}
export function host(p,settings,v){
  const {locale,direction,writingMode,colorPalette}=settings;
  const c=v.viewerLeaf?{...settings.comics,viewerLeaf:v.viewerLeaf}:settings.comics;
  return {locale,direction,layout:{writingMode},comics:p.resolveComicsConfig(c,locale),colorPalette,
    bodyText:p.DEFAULT_BODY_TEXT_CONFIG,calloutStyles:[],page:{dpi:v.dpi}};
}

export function plateControl(p,{text,resources,views,settings},time){
  const scripts=p.parseMarkdown(text).flatMap(b=>b.comic?[b.comic]:[]).map(s=>({
    ...s,panels:s.panels.map(panel=>({...panel,items:[]})),
  }));
  const files=new Map(resources.map(r=>[r.id,r]));
  const jobs=views.map(v=>({v,resolved:host(p,settings,v)}));
  const result=time('frames',()=>jobs.map(({v,resolved})=>scripts.map(s=>{
    const params={resolved,resources:files,sourceOffset:v.sourceOffset};
    if(s.kind==='strip'){
      const width=p.comicStripWidth(p.comicStripPlacement(s.attrs),v.contentBox.width,v.dpi);
      const height=p.comicStripExtent(s,width,v.dpi,false,v.contentBox.height);
      return p.layoutComicStrip(s,{...params,pageIndex:v.index,width,height,x:v.contentBox.x,y:v.contentBox.y});
    }
    return p.layoutComicPage(s,{...params,page:{index:v.index},trimBox:v.trimBox,bleedBox:v.bleedBox,
      contentBox:v.contentBox,mirrorMargins:v.mirrorMargins});
  })));
  return result.map((pages,i)=>pages.map((comic,n)=>({
    comic,spread:p.isComicSpread(scripts[n]),warnings:p.comicPageLayoutWarnings(comic),
    ...(scripts[n].kind==='strip'?{}:{leaf:p.comicViewerLeaf(jobs[i].resolved.comics,jobs[i].resolved,views[i].trimBox)}),
  })));
}
