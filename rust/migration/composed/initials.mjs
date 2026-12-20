// Compare the removed cluster, the text it displaces and its own ink.
// Include ordinary flow and frames that do not contain their heading.
import {capture} from './spacing.mjs';

const px=value=>({value,unit:'px'});
const fruit='Half past six in the morning. The sky at the edge of the city is still grey. '+
  'A bee leaves the hive and flies towards a garden full of white roses. A second bee comes and then another.';
const second='A yellow flower turns towards the sun.';
export function sample(key,values={}){
  const {cap={},settings={},width=524,height,receiver,mode='horizontal-tb',group='',text=fruit,
    level,heading,route=false,flow=false,style={},frame={},body={},own=true,locale='en'}=values;
  const type={fontSize:px(31),lineHeight:px(42),fontFamily:'EB Garamond',fontWeight:400,
    textAlign:'left',snapToGrid:false,firstLineIndent:px(0),hyphenation:{enabled:false}};
  const main={name:'body',width:px(width),...(height?{height:px(height)}:{}),...frame};
  const frames=[main];
  if(receiver){
    main.next='tail';
    frames.push({name:'tail',width:px(receiver),height:px(1200),placement:{
      anchor:{to:'container',edge:'top-left'},offset:{y:px(height+15)}}});
  }
  if(route){
    frames.unshift({name:'name',takes:'h1',width:px(950)});
    main.flow=route==='flow';
    main.placement={anchor:{to:'container',edge:'top-left'},offset:{y:px(84)}};
  }
  const config={locale,layout:{layoutType:'single',writingMode:mode},
    page:{width:px(1580),height:px(2250)},header:{elements:[]},footer:{elements:[]},
    bodyText:{...type,...body},pageTemplates:[{id:'p',area:'trim',frames}],
    paragraphStyles:[{id:'start',name:'Start',...type,...(own?{dropCap:cap}:{}),...style}],
    headings:{fontFamily:'EB Garamond',levels:[{level:1,fontSize:px(43),lineHeight:px(56),
      breakBefore:{enabled:false},...(level?{dropCap:level}:{})}]},
    ...settings};
  delete config.bodyText.snapToGrid;
  const title=heading===undefined?'':'# Meadow'+(heading?' {' +heading+'}':'')+'\n\n';
  const para=group===null?text:':::paragraphs{style=start'+(group?' '+group:'')+'}\n'+text+'\n:::';
  const story=(route?'':title)+para;
  const markdown=flow?story:'::::page{template=p}\n'+(route?title:'')+
    ':::frame{slot=body}\n'+story+'\n:::\n::::';
  return {key,markdown,resources:[],config};
}

export function cases(){
  const examples=[
    ['plain',{own:false}],['default',{}],['off',{group:'dropcap=off'}],
    ['enable',{group:'dropCap',own:false}],['number',{group:'dropcap=2',own:false}],
    ['raised-override',{group:'dropcap=4',cap:{lines:5,sink:3}}],
    ['raised',{cap:{lines:4,sink:2}}],['one',{cap:{lines:1}}],
    ['several',{cap:{characters:3,lines:2}}],
    ['font',{cap:{fontSize:px(130),fontWeight:700,fontFamily:'EB Garamond',color:{model:'hex',hex:'#893021'}}}],
    ['italic',{cap:{italic:true}}],['gap',{cap:{gap:px(25)}}],['no-gap',{cap:{gap:px(0)}}],
    ['space',{text:'A '+fruit}],['multi-space',{text:'A   '+fruit}],
    ['integer',{text:'1876, '+fruit,cap:{characters:4,lines:2}}],
    ['cluster',{text:'A\u0301gua e vento. '+fruit}],['pair',{text:'E\u0301te\u0301. '+fruit,cap:{characters:2}}],
    ['non-bmp',{text:'𝔸ngels. '+fruit}],['flag',{text:'🇮🇹 '+fruit}],
    ['punctuation',{text:'— '+fruit}],['bold',{text:'**Half past six** in the morning. '+fruit}],
    ['link',{text:'[Half past six](https://example.org) in the morning. '+fruit}],
    ['quote',{text:'«'+fruit+'»'}],['hang',{text:'“‘'+fruit+'’”',cap:{punctuation:'hang'}}],
    ['retain',{text:'¿'+fruit+'?',cap:{punctuation:'text'}}],
    ['small',{cap:{leadIn:{words:3}}}],['upper',{cap:{leadIn:{words:3,uppercase:true}}}],
    ['lead',{cap:{leadIn:{words:'line'}}}],['lead-uppercase',{cap:{leadIn:{words:'line',uppercase:true}}}],
    ['both',{cap:{leadIn:{words:3,smallCaps:true,uppercase:true}}}],
    ['each',{cap:{each:true},text:fruit+'\n\n'+second}],['first',{text:fruit+'\n\n'+second}],
    ['indent',{style:{firstLineIndent:px(51)}}],['justify',{style:{textAlign:'justify'}}],
    ['hanging',{style:{firstLineIndent:px(51),hangingIndent:true}}],
    ['heading',{group:null,own:false,heading:'',level:{lines:2}}],
    ['heading-ask',{group:null,own:false,heading:'dropcap=3'}],
    ['heading-skip',{own:false,heading:'dropcap=off',level:{lines:2}}],
    ['heading-group',{heading:'',level:{lines:2},cap:{lines:4}}],
    ['heading-frame',{group:null,own:false,heading:'',level:{lines:2},route:true}],
    ['heading-flow',{group:null,own:false,heading:'',level:{lines:2},route:'flow'}],
    ['heading-flow-off',{group:'dropcap=off',own:false,heading:'',level:{lines:3},route:'flow'}],
    ['hebrew',{text:'שלום עברית. '+fruit,locale:'he'}],
    ['arabic',{text:'سلام عليكم. '+fruit,locale:'ar'}],['arabic-alone',{text:'باب. '+fruit,locale:'ar',cap:{characters:2}}],
    ['cjk',{text:'湖のほとりに小さな村があります。川はどのように流れますか。',locale:'ja'}],
    ['vertical',{mode:'vertical-rl'}],['rtl',{settings:{direction:'rtl'}}],
    ['opposite',{group:'dir=rtl'}],
    ['reverse',{group:'dir=ltr',settings:{direction:'rtl'}}],
    ['hebrew-rtl',{text:'שלום עברית. '+fruit,locale:'he',settings:{direction:'rtl'}}],
    ['supplied-size',{cap:{fontSize:px(57),lines:3}}],
    ['long-quote',{text:'«¿'+fruit,cap:{punctuation:'text',leadIn:{words:3}}}],
    ['no-next',{text:'A'}],
    ['short-word',{text:'A bee. '+fruit,cap:{characters:3}}],
    ['cited',{text:'*This* **is** the first sentence of the day. '+fruit,cap:{leadIn:{words:3}}}],
    ['linked',{height:168,receiver:524}],['linked-change',{height:168,receiver:652}],
    ['linked-short',{height:85,receiver:524}],['linked-narrow',{height:126,receiver:440}],
    ['linked-raised',{height:137,receiver:510,cap:{lines:4,sink:2}}],
    ['linked-lead',{height:127,receiver:730,cap:{leadIn:{words:3}}}],['columns',{height:220,width:1036,frame:{columns:2,columnGap:px(32)}}],
  ];
  for(const name of ['shrink','reserve','skip']){
    for(const [key,text]of [['single','Day.'],['double','An early day beside a river of stone.']]){
      examples.push([name+'-'+key,{text,cap:{lines:4,shortParagraph:name}}]);
    }
  }
  return [...examples.map(([k,o])=>sample(k,o)),...examples.filter(([k])=>[
    'default','heading','heading-ask','heading-skip','heading-group','cluster','upper','each','first','hang','raised',
    'shrink-single','reserve-single','skip-single','opposite','rtl','retain','space','arabic','vertical',
  ].includes(k)).map(([k,o])=>sample('flow-'+k,{...o,flow:true}))];
}

export function details(layout,document){
  layout.initialNotes=layout.warnings.filter(w=>w.kind==='dropCap')
    .map(w=>[w.reason,w.handling??null,w.lines??null,w.pageIndex,w.sourceStart,w.sourceEnd]);
  for(const page of layout.pages){
    page.initials=document.blocks.filter(b=>b.pageIndex===page.index&&b.dropCap).map(b=>{
      const d=b.dropCap;
      return {text:d.text,size:d.fontSizePx,width:d.width,x:d.x,baseline:d.baselineY,lines:d.lines,sink:d.sink,
        start:d.sourceStart,end:d.sourceEnd,plain:[d.plainStart,d.plainEnd],word:d.word,rest:d.wordRest,
        hanging:d.hang?[d.hang.text,d.hang.x,d.hang.baselineY,d.hang.width]:null,
        first:b.lines.map(l=>[l.text,l.sourceStart,l.sourceEnd,l.bbox,l.baseline])};
    });
  }
}
export function run(p,src,assets){
  capture(p,assets,cases(),['default','lead','linked-change'],details);
}
