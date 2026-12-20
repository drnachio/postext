// Track every line on both sides of page and column boundaries.
import {capture} from './spacing.mjs';
import {details,sample} from './initials.mjs';

const px=value=>({value,unit:'px'});
const fruit='Half past six in the morning. The sky at the edge of the city is still grey. '+
  'A bee leaves the hive and flies towards a garden full of white roses. A second bee comes and then another.';
const second='A yellow flower turns towards the sun.';
const pair=fruit+'\n\n'+fruit+'\n\n'+second;
export function cases(){
  const examples=[];
  for(const height of [85,126,168,209,211,252,297,420]){
    const settings={page:{height:px(height+132),width:px(656),margins:{
      left:px(66),right:px(66),top:px(66),bottom:px(66)}}};
    for(const [key,text,cap,more]of [
      ['control',pair,undefined,{own:false}],
      ['opening',pair,{each:true}],['raised',pair,{lines:4,sink:2,each:true}],
      ['first',pair,{lines:3}],['single',second+'\n\n'+fruit,{each:true}],
      ['shrink','An early day beside a river of stone.\n\n'+fruit,{lines:4,shortParagraph:'shrink',each:true}],
      ['after',fruit,{lines:3},{heading:''}],['off',fruit+'\n\n'+second,{lines:4},{group:'dropcap=off'}],
      ['space',pair,{lines:2,each:true},{style:{spaceBetween:px(17)}}],
      ['lead',pair,{leadIn:{words:'line'},each:true}],
    ]){
      examples.push(sample(key+'-'+height,{flow:true,settings,text,cap,...more}));
    }
  }
  return examples;
}

export function run(p,src,assets){
  capture(p,assets,cases(),['opening-126','raised-211','lead-420'],(layout,doc)=>{
    details(layout,doc);
    for(const page of layout.pages){
      page.flowInk=doc.blocks.filter(b=>b.pageIndex===page.index&&b.type==='paragraph')
        .flatMap(b=>b.lines.map(l=>[l.text,l.sourceStart,l.sourceEnd,l.bbox,l.baseline]));
    }
  });
}
