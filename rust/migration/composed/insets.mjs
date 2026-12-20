// Named paragraph fences within a frame, including a cut after a callout.
import { capture } from './spacing.mjs';

const px = value => ({value,unit:'px'});
const page=(id,t,body='')=>'::::page{template='+t+' id='+id+'}\n'+body+'\n::::';
const box=s=>':::frame{slot=body}\n'+s+'\n:::';
const inset=s=>':::callout{type="aside"}\n'+s+'\n:::';
const named=(s,k='text')=>':::paragraphs{style="'+k+'"}\n'+s+'\n:::';
const ab='First line.\n\nSecond line.';
const pair=named('First line.')+'\n\n'+named('Second line.','tail');
function frame(key,source,options={}) {
  const {height=1100,width=1020,gap=13,body={},style={},tail={},settings={},padding=8,cut=false}=options;
  const region={name:'body',width:px(width),height:px(height)};
  const mark={fontSize:px(38),lineHeight:px(52),textAlign:'left',snapToGrid:false,firstLineIndent:px(0)};
  const paragraph={...mark,marginTop:px(0),marginBottom:px(0)};
  const forward={overflow:{continueIn:'page:b#body',mark:false}};
  const space=px(padding);
  return {key,markdown:page('a','p',box(source))+(cut?'\n\n'+page('b','q'):''),resources:[],
    config:{pageTemplates:[{id:'p',frames:[{...region,...(cut?forward:{})}]},
        {id:'q',frames:[{...region,height:px(1880)}]}],
      calloutStyles:[{id:'aside',name:'Aside',body:{...mark,...body},title:'',
        padding:{top:space,left:space,bottom:space,right:space},marginTop:px(0),marginBottom:px(0),
        border:{enabled:false},stripe:{enabled:false},icon:{kind:'none'},snapToGrid:false}],
      paragraphStyles:[{...paragraph,id:'text',name:'First',...style},{...paragraph,id:'tail',name:'Tail',...tail}],
      layout:{layoutType:'single'},header:{elements:[]},footer:{elements:[]},
      bodyText:{...mark,hyphenation:{enabled:false},fontFamily:'EB Garamond',
        paragraphSpacing:px(gap),...settings}}};
}
function cases(src) {
  const more='\n\nThird line.\n\nFourth line.\n\nFifth line.';
  const margin={marginBottom:px(23)},next={marginTop:px(27)};
  const compact={paragraphSpacing:false};
  const add={paragraphContainerSpacing:'add'};
  const cut=(height,opts={})=>({height,cut:true,...opts});
  const imported=src.toString().trim().split('\n').map(s=>JSON.parse(s)).find(r=>r.key==='idml-anchored-0');
  return [
    frame('ordinary',ab),
    frame('plain',inset(ab)),
    frame('without',inset(ab),{body:compact}),
    frame('line',inset(ab),{body:{paragraphSpacing:true}}),
    frame('dimension',inset(ab),{body:{paragraphSpacing:px(21)}}),
    frame('one-style',inset(named(ab))),
    frame('two-styles',inset(pair)),
    frame('pairs-tight',inset(pair),{body:compact}),
    frame('same',inset(named('First line.')+'\n\n'+named('Second line.'))),
    frame('between',inset(named(ab)),{style:{spaceBetween:px(17)}}),
    frame('between-outer',inset(named(ab)+'\n\nThird line.'),{style:{spaceBetween:px(17)}}),
    frame('left',inset(named('First line.')+'\n\nSecond line.')),
    frame('right',inset('First line.\n\n'+named('Second line.'))),
    frame('margins',inset(pair),{style:margin,tail:next}),
    frame('small',inset(pair),{style:{marginBottom:px(5)}}),
    frame('add',inset(pair),{settings:add}),
    frame('add-margins',inset(pair),{style:margin,tail:next,settings:add}),
    frame('add-local',inset(pair),{style:{spacing:'add'}}),
    frame('negative',inset(pair),{tail:{marginTop:px(-5)}}),
    frame('nested',inset('First line.\n\n'+inset(pair)+'\n\nFourth line.')),
    frame('outside',pair),
    frame('at-end','Intro.\n\n'+inset(pair)),
    frame('outside-add',pair,{settings:add}),
    frame('cut',inset(pair)+more,cut(165)),
    frame('cut-intro','Intro.\n\n'+inset(pair)+more,cut(223)),
    frame('cut-margin',inset(pair)+more,cut(183,{style:margin,tail:next})),
    frame('cut-empty',inset(pair)+more,cut(180,{body:compact})),
    frame('cut-single',inset('Inside.')+more,cut(107)),
    frame('cut-plain',inset(ab)+more,cut(167)),
    frame('cut-named',named(ab)+more,cut(132)),
    frame('cut-next','Intro.\n\n'+inset(pair)+more,cut(105)),
    frame('two',inset(pair)+'\n\n'+inset(pair)+more,cut(200)),
    frame('nested-cut',inset('First line.\n\n'+inset(pair))+more,cut(255)),
    imported,
  ];
}
export function run(p,src,assets) {
  capture(p,assets,cases(src),['plain','two-styles','cut']);
}
