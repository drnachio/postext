// Compare visible repeats independently of source and reading order.
import { capture } from './spacing.mjs';

const px = value => ({value,unit:'px'});
const box=(slot,text)=>':::frame{slot='+slot+'}\n'+text+'\n:::';
function control(key,x,width,options={}) {
  const {height=189,offset=113,cross=true,angle=0,gutter=0,direction='ltr',mode='horizontal-tb',
    layer=2,bleed=0,area='trim',repeat=false,more=false,body='A line on both pages.',empty=false,binding}=options;
  const vertical=mode!=='horizontal-tb';
  function slot(name,u,v,w,h,fields={}) {
    const values=vertical?[v,u,h,w]:[u,v,w,h];
    return {name,width:px(values[2]),height:px(values[3]),placement:{
      anchor:{to:'container',edge:'top-left'},offset:{x:px(values[0]),y:px(values[1])}},...fields};
  }
  const main=slot('band',x,offset,width,height,{crossGutter:cross,rotate:angle,layer});
  const frames=more?[slot('one',50,530,320,286,{layer:4}), main,
    slot('two',1220,530,480,286,{layer:1})]:[main];
  const text=[...more?[box('two','Second side.')]:[],...empty?[]:[box('band',body)],
    ...more?[box('one','First side.')]:[]].join('\n\n');
  const sheet='::::page{template=p spread}\n'+text+'\n::::';
  return {key,markdown:repeat?sheet+'\n\n'+sheet:sheet,resources:[],
    config:{pageTemplates:[{id:'p',spread:true,area,gutter:px(gutter),frames}],
      page:{width:px(1000),height:px(1400),margins:{top:px(54),bottom:px(76),left:px(90),right:px(40),mirror:true},
        ...binding?{binding}:{},...bleed?{cutLines:{enabled:true,bleed:px(bleed),markLength:px(0),markOffset:px(0)}}:{}},
      layout:{layoutType:'single',writingMode:mode},header:{elements:[]},footer:{elements:[]},direction,
      bodyText:{hyphenation:{enabled:false},fontFamily:'EB Garamond',fontSize:px(32),lineHeight:px(42),
        textAlign:'center',firstLineIndent:px(0)}}};
}
function cases() {
  const keeper={cross:false,gutter:52,body:'On one side.'};
  const cards={more:true};
  const rtl={direction:'rtl'};
  const vertical={mode:'vertical-rl',body:'文字。'};
  const same={...vertical,mode:'vertical-lr'};
  return [
    control('first',50,341),control('second',1200,532),
    control('center',700,600),control('owner-left',571,600),control('owner-right',829,600),
    control('touch',700,300),control('near',700,300.48),control('cross',700,300.51),
    control('after',999.8,372),control('empty',700,600,{empty:true}),
    control('cards',700,600,cards),control('cards-back',800,600,{more:true,layer:0}),
    control('wide',0,2000),control('mark',720,601,{angle:7}),
    control('turned',890,94,{angle:90,height:456,body:'Ink'}),
    control('twice',800,600,{repeat:true}),control('bleed',700,600,{bleed:25}),
    control('content',700,600,{area:'content'}),control('padding',700,600,{gutter:72}),
    control('shrink',600,690,keeper),control('shift',600,418,keeper),
    control('away',300,321,keeper),control('shift-right',982,411,keeper),
    control('shrink-right',850,601,keeper),control('spine-zero',720,560,{...keeper,gutter:0}),
    control('rtl',700,600,rtl),control('rtl-next',810,630,rtl),
    control('rtl-left',450,600,rtl),control('rtl-cards',700,600,{...rtl,more:true}),
    control('binding',740,610,{binding:'right'}),
    control('ink-in-bleed',710,560,{bleed:25,area:'bleed'}),
    control('rtl-bleed',793,510,{...rtl,bleed:25}),
    control('vertical-bleed',700,600,{...vertical,bleed:25}),
    control('vertical-binding',700,600,{...vertical,binding:'right'}),
    control('rtl-binding',700,600,{...rtl,binding:'right'}),
    control('vertical',700,600,vertical),control('vertical-next',800,600,vertical),
    control('vertical-left',700,600,same),control('vertical-left-next',800,600,same),
    control('vertical-keep',700,600,{...keeper,...vertical}),control('mirror-keep',700,600,{...keeper,...rtl}),
  ];
}
function details(layout,doc) {
  for(const [i,page] of doc.pages.entries()) {
    const c=page.composed;
    if(!c)continue;
    const target=layout.pages[i];
    target.facing=c.facingPage;
    target.clip=c.sheetClip;
    for(const [n,f] of c.frames.entries()) {
      if(f.facingBlocks)target.frames[n].replica=f.facingBlocks.flatMap(b=>
        b.lines.map(l=>[l.text,l.sourceStart,l.sourceEnd,l.bbox,l.baseline]));
    }
  }
}
export function run(p,src,assets) {
  capture(p,assets,cases(),['center','cards','shrink'],details);
}
