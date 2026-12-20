// Isolate type settings and collapsed margins from named-page routing.
import { writeFileSync } from 'node:fs';
import { projectLayout } from './layout-view.mjs';

const px = value => ({value,unit:'px'});
const pt = value => ({value,unit:'pt'});
const style = (id,top,bottom,extra={}) => ({
  id,name:id,fontSize:px(38),lineHeight:px(60),firstLineIndent:px(0),textAlign:'left',
  marginTop:px(top),marginBottom:px(bottom),spaceBetween:px(9),snapToGrid:false,...extra,
});
const passage = (id,text) => ':::paragraphs{style='+id+'}\n'+text+'\n:::';
const pair = () => passage('a','Upper line.')+'\n\n'+passage('b','Lower line.');
const list = (n=3,from=1) => Array.from({length:n},(_,i)=>(i+from)+'. A line').join('\n');
function frame(key,source,settings={},width=880) {
  const {bodyText,...config} = settings;
  return {key,markdown:'::::page{template=p}\n:::frame{slot=body}\n'+source+'\n:::\n::::',resources:[],
    config:{pageTemplates:[{id:'p',frames:[{name:'body',width:px(width),height:px(2020)}]}],
      layout:{layoutType:'single'},header:{elements:[]},footer:{elements:[]},
      bodyText:{hyphenation:{enabled:false},fontFamily:'EB Garamond',...bodyText},...config}};
}
function cases(src) {
  const book=src.find(d=>d.key==='idml-book-flow-0').config;
  const {bodyText,orderedLists,unorderedLists}=book;
  const sample={bodyText,orderedLists,unorderedLists};
  const quote='> A keeper trims the wick before dusk.';
  const margin = (key,lower,upper) => frame(key,pair(),{paragraphStyles:[style('a',0,lower),style('b',upper,0)]});
  const data = [
    frame('quote',quote,sample),
    frame('quote-wrapped',quote,sample,440),
    frame('quote-inherit',quote,{bodyText:{firstLineIndent:px(31),blockquote:{indent:px(13)}}}),
    frame('quote-own',quote,{bodyText:{firstLineIndent:px(31),blockquote:{indent:px(13),firstLineIndent:px(14)}}}),
    frame('quote-zero',quote,{bodyText:{firstLineIndent:px(31),blockquote:{indent:px(13),firstLineIndent:px(0)}}}),
    frame('quote-hanging',quote,{bodyText:{hangingIndent:true,firstLineIndent:px(31),blockquote:{indent:px(13),firstLineIndent:px(17)}}},420),
    margin('collapsed-larger',75,30),margin('collapsed-smaller',15,30),margin('collapsed-equal',35,35),
    margin('before',0,18),margin('after',40,0),margin('no-gap',0,0),
    frame('consecutive',passage('a','Upper line.\n\nLower line.'),{paragraphStyles:[style('a',28,42)]}),
    frame('numbered',list(),sample),
    frame('numbered-across-ten',list(4,8),sample),
    frame('numbered-roman',list(7),{...sample,orderedLists:{...orderedLists,numberFormat:'upper-roman'}}),
    frame('numbered-size',list(),{...sample,orderedLists:{...orderedLists,fontSize:pt(17),gap:px(13)}}),
    frame('numbered-split',list(3)+'\n\nBreak.\n\n'+list(3,81),sample),
    frame('unordered','- A line\n- A line\n- A line',sample),
    frame('explicit-indent',passage('a','The edge of a map in the afternoon.'),{
      paragraphStyles:[style('a',0,0,{indent:px(23),firstLineIndent:px(19),hangingIndent:px(53)})]},439),
  ];
  return data;
}

export function run(p,src,assets) {
  const inputs=cases(src.toString().split('\n').filter(Boolean).map(s=>JSON.parse(s)));
  capture(p,assets,inputs,['quote','numbered-across-ten','collapsed-larger']);
}

export function capture(p,assets,inputs,timed,details) {
  const expected=[],times=[];
  for(const {key,config,markdown,resources} of inputs) {
    const build=()=>p.buildDocument({markdown,resources},config);
    const doc=build();
    const layout=projectLayout(p,doc);
    details?.(layout,doc);
    expected.push({key,layout});
    if(timed.includes(key)){
      const ms=[];
      for(let i=0;i<106;i++) {
        const start=performance.now();
        const value=build();
        const elapsed=performance.now()-start;
        if(value.pages.length!==doc.pages.length) throw Error(key);
        if(i>=5) ms.push(Math.round(elapsed*1e6)/1e6);
      }
      times.push({key,ms});
    }
  }
  for(const [name,rows] of Object.entries({inputs,expected,times})){
    writeFileSync(assets(name+'.ndjson'),rows.map(v=>JSON.stringify(v)+'\n').join(''),{flag:'wx'});
  }
  console.log(p.activeEngineKind(),expected.length,'cases');
}
