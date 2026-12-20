// Outline admission, numbered and unnumbered titles, leaders, folios
// and dividers. Each control is a complete publication with real text.
import { capture } from './spacing.mjs';
import { marker,markers } from './framelists.mjs';

const px=value=>({value,unit:'px'});
const pt=value=>({value,unit:'pt'});
const red={model:'hex',hex:'#8f4021'};
const one={level:1,fontSize:px(38),lineHeight:px(53),numberWidth:px(68),numberGap:px(14)};
const two={level:2,fontSize:px(27),lineHeight:px(40),indent:px(53),marginTop:px(7)};
const first='# Morning\n\nAt the river.';
const book=first+'\n\n## The towpath\n\nThe edge of the canal.\n\n# Evening\n\nAt the harbour.';
const longer='# The meeting of the two rivers above our town\n\n## The source of the river\n\n# Sailing downstream from the mountains to the ocean';
const unfinished=':::part{number="A" title="The river"}\n\n'+first+
  '\n\n## Spring\n\n:::part{number="B" title="Downstream"}\n\n# Summer\n\n## Autumn';
const parts=unfinished.replaceAll('"}\n\n','"}\n:::\n\n');
const hidden={id:'quiet',numbered:false,toc:false};
const plain={id:'plain',numbered:false};
const series=Array.from({length:10},(_,i)=>'# Section '+(i+1)+'\n\n## Path '+(i+1)).join('\n\n');

function sample(key,options={}){
  const {flow=false,width=930,height,columns,next,config={},settings={},body={},source=book,attrs=''}=options;
  const directive=':::toc'+(attrs?'{'+attrs+'}':'');
  const label={name:'rows',width:px(width),takes:'toc',
    ...(height?{height:px(height)}:{}),...(columns?{columns,columnGap:px(31)}:{}),...(next?{next:'tail'}:{})};
  const frames=[label];
  if(next)frames.push({name:'tail',width:px(next.width??width),height:px(1300),placement:{
    anchor:{to:'#rows',edge:'bottom-left'},offset:{y:px(15)}}});
  const page='::::page{template=p}\n'+directive+'\n::::';
  return {key,config:{layout:{layoutType:'single'},header:{elements:[]},footer:{elements:[]},
    bodyText:{fontFamily:'EB Garamond',hyphenation:{enabled:false},fontSize:px(32),lineHeight:px(46),
      firstLineIndent:px(0),textAlign:'left',snapToGrid:false,...body},
    headings:{fontFamily:'EB Garamond',levels:[{level:1,breakBefore:{enabled:false}},{level:2}]},
    parts:{page:false},headingStyles:[hidden,plain],pageTemplates:[{id:'p',frames}],
    toc:{levels:[one,two],...settings},...config},resources:[],
    markdown:(flow?directive:page)+'\n\n'+source};
}

export function cases(){
  const titles='# Morning {style="quiet"}\n\n# Evening {style="plain"}\n\n# Night';
  const options=[
    ['basic',{}],['single',{source:first}],['wrapped',{source:longer,width:421}],
    ['narrow',{source:longer,width:329}],['last-line',{source:longer,width:575}],
    ['parts',{source:parts,attrs:'keep="part"',settings:{parts:{height:pt(34),marginTop:pt(12),marginBottom:pt(4)}}}],
    ['open-part',{source:unfinished,attrs:'keep="part"',settings:{parts:{height:pt(34),marginTop:pt(12),marginBottom:pt(4)}}}],
    ['no-parts',{source:parts,settings:{parts:{enabled:false}}}],
    ['range',{attrs:'levels="1–2"'}],['reversed',{attrs:'levels="2-1"'}],
    ['only-two',{attrs:'levels="2"'}],['higher',{attrs:'levels="3"',source:'# First\n\n### Higher'}],
    ['empty',{attrs:'levels="5"'}],['invalid',{attrs:'levels="no"'}],
    ['defaults',{config:{toc:{}}}],['configured-two',{settings:{levels:[two]}}],
    ['without-leader',{settings:{leader:{enabled:false}}}],
    ['leader',{settings:{leader:{char:'· ',fontSize:px(21),gap:px(10),color:red}}}],
    ['reserve',{width:483,source:longer,settings:{pageNumber:{fontSize:px(37),width:px(148),color:red}}}],
    ['em',{settings:{levels:[{...one,lineHeight:{value:1.75,unit:'em'}},two]}}],
    ['unnumbered',{source:titles,settings:{unnumbered:{fontSize:px(29),indent:px(42)}}}],
    ['skip',{source:titles}],['force',{source:titles.replace('quiet"','quiet" toc="true"')}],
    ['remove',{source:'# First {toc="false"}\n\n# Second {toc="no"}\n\n# Third'}],
    ['explicit',{config:{headings:{fontFamily:'EB Garamond',levels:[{level:1,numberingTemplate:'Chapter {1}'}]}}}],
    ['rich',{source:'# The *first* trip\n\n## **Strong** currents'}],
    ['author',{source:'# First {author="Rose Hill"}\n\n# Second',
      settings:{subtitle:{enabled:true,fontSize:px(26),indent:px(39)}}}],
    ['later',{source:first+'\n\n:::pagebreak\n\n# Evening'}],
    ['custom-page',{config:{page:{pageNumbering:{format:'lower-roman',start:7}}}}],
    ['collapsed',{source:'# First {hidden="true"}\n\n# Last'}],
    ['no-level1',{attrs:'levels="2,4,6"',source:book+'\n\n#### Still here\n\n###### Deep'}],
    ['roman',{config:{headings:{fontFamily:'EB Garamond',levels:[{level:1,numberingTemplate:'{1:upper-roman}',breakBefore:{enabled:false}}]}}}],
    ['columns',{source:series,columns:2,height:638}],
    ['chain',{source:series,height:252,next:{}}],
    ['change-width',{source:longer,width:489,height:221,next:{width:426}}],
    ['rtl',{config:{direction:'rtl'}}],
    ['vertical',{config:{layout:{layoutType:'single',writingMode:'vertical-rl'}}}],
  ];
  return [...options.map(([key,opts])=>sample('frame-'+key,opts)),
    ...options.filter(([,o])=>!o.next&&!o.columns&&!o.width).map(([key,opts])=>sample('flow-'+key,{...opts,flow:true}))];
}
function inspect(layout,document){
  markers(layout,document);
  for(const page of layout.pages){
    const rows=document.blocks.filter(b=>b.pageIndex===page.index&&(b.tocPart||b.tocEntry));
    page.contents=rows.map(b=>({
      start:b.sourceStart,end:b.sourceEnd,role:b.tocPart?'part':'entry',page:b.tocPart?.pageIndex??b.tocEntry?.pageIndex,
      title:b.tocPart?.title,number:b.tocPart?.number,heading:b.tocEntry?.headingSource,marker:marker(b),
      lines:b.lines.map(l=>[l.text,l.sourceStart,l.sourceEnd,l.bbox,l.baseline]),
      leaders:b.lines.flatMap(l=>l.segments?.filter(s=>s.leader).map(s=>[s.text,s.width])??[]),
    }));
  }
}
export function run(p,src,assets){
  capture(p,assets,cases(),['frame-basic','frame-wrapped','frame-parts'],inspect);
}
