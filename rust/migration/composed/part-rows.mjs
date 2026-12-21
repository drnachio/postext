// Compare the visible design and the single, independently measured
// reservation of each part. Leave the existing 67 controls intact.
import {cases as inherited} from './contents.mjs';
const pt=value=>({value,unit:'pt'});
const red={model:'hex',hex:'#894477'};
const blue={model:'hex',hex:'#2e5070'};
const levels=[{level:1,fontSize:pt(12),lineHeight:pt(19),numberWidth:pt(22),numberGap:pt(5)}];
const index=':::toc{levels="1"}';
const mark=(title,number='IV',palette='')=>':::part{title="'+title+'" number="'+number+'"'+palette+'}\n:::';
const book=(a='Foundations',b='Estuary')=>[mark(a),'# Source',mark(b,'VIII'),'# River'].join('\n\n');
const frame='::::page{template=p}\n'+index+'\n::::';
const shift=(x=0,y=0)=>({x:pt(x),y:pt(y)});
const anchor=(edge,x=0,size={},y=0)=>({anchor:{to:'container',edge},offset:shift(x,y),size});
const text=(id,content,edge='left',x=0,style={})=>({kind:'text',id,content,
  fontFamily:'EB Garamond',fontSize:pt(12),color:blue,placement:anchor(edge,x),...style});
const custom=[
  {kind:'box',id:'band',style:{backgroundColor:{...red,paletteId:'accent'}},
    placement:anchor('left',0,{width:'fill',height:'fill'})},
  text('title','{numberDecimal} / {titleText}','left',4),
  text('folio','p. {pageNumber}','right',-4,{fontWeight:700,color:red}),
];
const long='The meeting of the two rivers above our town';
const ellipsis=(overflow)=>text('short','{titleText}','left',0,{
  overflow,placement:anchor('left',0,{width:pt(140),height:pt(24)}),align:'left'});
const attributed=mark('Upper waters','VIII',' palette="accent=#567732"')+'\n\n# First light';

export function rows(base){
  const cases=inherited();
  const add=(key,{source=book(),page=false,enabled=true,visible=true,design=[],height=24,config={},settings={},prefix=''}={})=>{
    const paper={...base.page,height:pt(410)};
    const designSpec={elements:design};
    const toc={levels,...settings,parts:{enabled,height:pt(height),design:designSpec,breakBefore:false,...settings.parts}};
    const pageTemplates=[{id:'p',frames:[{name:'rows',width:pt(254),takes:'toc'}]}];
    const layout={layoutType:'single'};
    const markdown=[prefix,page?frame:index,source].filter(Boolean).join('\n\n');
    const parts={...base.parts,page:visible};
    const headings={fontFamily:'EB Garamond',levels:[{level:1,breakBefore:{enabled:false}}]};
    const palette=[{id:'accent',name:'Accent',value:red}];
    cases.push({key,markdown,config:{...base,page:paper,layout,toc,parts,pageTemplates,headings,colorPalette:palette,...config}});
  };
  add('book');
  add('frame-book',{page:true});
  add('running',{visible:false});
  add('without-number',{source:mark('First light','')});
  add('without-title',{source:mark('')});
  add('hidden',{enabled:false});
  add('prefix',{prefix:'A small introduction.\n\n:::pagebreak'});
  add('roman',{config:{page:{...base.page,pageNumbering:{format:'lower-roman',startAt:5}}}});
  add('double',{config:{layout:{layoutType:'double'}}});
  add('rtl',{config:{direction:'rtl'}});
  add('vertical-rl',{config:{layout:{layoutType:'single',writingMode:'vertical-rl'}}});
  add('high',{height:43});
  add('short',{height:13});
  add('default-crop',{source:book(long,long+' and its sources'),config:{page:{...base.page,width:pt(190)}}});
  add('styled',{settings:{levels:[{...levels[0],fontFamily:'Open Sans',fontSize:pt(15),color:red,fontWeight:700,italic:true}],
    pageNumber:{fontWeight:400,color:blue,fontFamily:'EB Garamond',fontSize:pt(7)}}});
  add('separator',{config:{headings:{levels:[{level:1,numberSeparator:' — ',breakBefore:{enabled:false}}]}}});
  add('forced',{source:book('Across  \\\\   the water','High\\\\tide')});
  add('band',{design:custom});
  add('framed-band',{page:true,design:custom});
  add('palette',{source:attributed,design:custom});
  add('alignment',{design:['left','center','right'].map((align,i)=>text('a'+i,'{titleText}','left',0,{
    align,placement:anchor('left',0,{width:'fill',height:'fill'}),verticalAlign:['top','middle','bottom'][i]})),height:49});
  add('figures',{design:[text('figures','{number} {numberDecimal} {numberRomanLower} {numberAlpha}') ]});
  add('footer',{design:[text('foot','{titleText} · {pageNumber}/{totalPages}')]});
  add('rule',{height:35,design:[...custom,{id:'line',kind:'rule',color:blue,thickness:pt(1),direction:'horizontal',
    placement:anchor('bottom',0,{width:'fill'})}]});
  for(const kind of ['ellipsis-start','ellipsis-middle','ellipsis-end','wrap','clip']){
    add(kind,{source:mark(long),design:[ellipsis(kind)],height:56});
  }
  add('leader',{design:[text('dots','{number} {titleText} {leader} {pageNumber}','left',0,{
    placement:anchor('left',0,{width:'fill',height:pt(24)})})]});
  // Variants of leaders whose characters are painted in separate runs.
  const row=content=>[text('guide',content,'left',0,{placement:anchor('left',0,{width:'fill'})})];
  const single=row('{number} {titleText}{leader}{pageNumber}');
  add('leader-no-spaces',{design:single});
  add('leader-start',{design:row('{leader} {pageNumber}')});
  add('leader-end',{design:row('{number} {titleText} {leader}')});
  add('leader-only',{design:row('{leader}')});
  add('leader-twice',{design:row('{number} {titleText} {leader} {leader}{pageNumber}')});
  add('leader-off',{design:single,settings:{leader:{enabled:false}}});
  add('leader-short',{design:[text('small','{titleText} {leader} {pageNumber}','left',0,{
    placement:anchor('left',0,{width:pt(61)})})]});
  add('leader-auto',{design:[text('small','{titleText} {leader} {pageNumber}')]});
  add('leader-rtl',{design:single,config:{direction:'rtl'}});
  add('leader-vertical',{design:single,config:{layout:{layoutType:'single',writingMode:'vertical-rl'}}});
  add('leader-long',{design:single,source:book(long+' to the sea and all who sail on it',long)});
  add('leader-weights',{design:single,settings:{leader:{char:'·',fontWeight:700,fontSize:pt(15),color:red}}});
  add('leader-part',{design:single,settings:{leader:{fontWeight:700,fontSize:pt(15),color:red},parts:{
    leader:{fontWeight:400,fontSize:{value:0.75,unit:'em'},fontFamily:'Open Sans',color:blue}}}});
  add('leader-gap',{design:single,settings:{leader:{char:'_ ',gap:pt(7)}}});
  add('fence',{design:row('{number}: {titleText}'),source:book('Across  \\\\   the water','High\\\\tide')});
  add('light',{settings:{pageNumber:{fontWeight:700,color:red,fontSize:pt(20)}}});
  add('body',{config:{bodyText:{...base.bodyText,color:blue,fontFamily:'Open Sans',fontSize:pt(15)}}});
  add('multiple-labels',{design:[text('one','{number} {titleText}'),text('two','{pageNumber}','right',-5),
    text('three','{pageNumber}','right',-20)]});
  add('uppercase',{design:[text('label','{titleText}','center',0,{textTransform:'uppercase'})]});
  add('lowercase',{design:[text('label','{titleText}','center',0,{textTransform:'lowercase'})]});
  add('line-height',{design:[text('label','{titleText}','left',0,{lineHeight:pt(17)})]});
  add('inherited-number-separator',{config:{headings:{levels:[{level:1,numberSeparator:'',breakBefore:{enabled:false}}]}}});
  add('with-missing-label',{source:mark('First', 'XXVII'),visible:false});
  add('page-anchor',{design:[text('x','{titleText}','left',0,{
    placement:{anchor:{edge:'top-left',to:'page'},offset:shift(7,11)}})]});
  add('multi-frame',{page:true,source:book()+'\n\n'+book('A short walk','In the vale')});
  for(const key of ['start','end','middle']){
    add('divide-'+key,{source:mark('The river — past the banks and into the sea'),design:[ellipsis('ellipsis-'+key)]});
  }
  return cases;
}

const rect=b=>[b.x,b.y,b.width,b.height];
export function project(doc){
  const parts=[],design=[],folio=doc.pages.map(page=>page.pageLabel);
  for(const b of doc.blocks){
    const t=b.tocPart;
    if(!t)continue;
    parts.push([b.pageIndex,t.number,t.title,t.pageLabel,t.pageIndex??null,rect(b.bbox)]);
    for(const e of b.designOverlay?.blocks??[]){
      const value=e.kind==='text'?e.lines.map(l=>[l.text,l.xOffset,l.baselineY,l.width]):[];
      design.push([b.pageIndex,e.kind,e.elementId,rect(e.bbox),(e.color??e.box?.backgroundColor)?.toLowerCase()??null,value]);
    }
  }
  return {parts,design,folio};
}
