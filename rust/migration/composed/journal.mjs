// Isolate the same words, families and physical measures as the three
// language editions. A standalone frame rules out changes in its neighbours.
import {capture} from './spacing.mjs';

const px=value=>({value,unit:'px'});
const mm=value=>({value,unit:'mm'});
const pos=(x,y)=>({anchor:{to:'container',edge:'top-left'},offset:{x:px(x),y:px(y)}});
function one(doc,key,text,width,extra={},settings={}){
  const {locale,headings,bodyText,calloutStyles,paragraphStyles}=doc.config;
  const frame={name:'body',width,placement:pos(50,50),flow:true,...extra};
  return {key,markdown:'::::page{template=p}\n'+text+'\n::::',resources:[],config:{
    page:{width:px(1590),height:px(2340),dpi:150},locale,headings,bodyText,
    calloutStyles,paragraphStyles,header:{elements:[]},footer:{elements:[]},
    layout:{layoutType:'single'},pageTemplates:[{id:'p',area:'trim',frames:[frame]}],...settings}};
}
export function cases(src){
  const rows=[];
  for(const lang of ['en','es','de']){
    const doc=src.find(d=>d.key.includes('magazine-threaded-frames/'+lang+'/'));
    const heading=doc.markdown.match(/^# (.*)$/m)[1];
    const quote=doc.markdown.split(':::frame{slot="cita"}\n')[1].split('\n:::')[0];
    const end=doc.markdown.split(':::paragraphs{style="colofon"}\n')[1].split('\n:::')[0];
    const {headings,bodyText,calloutStyles,paragraphStyles}=doc.config;
    const q=calloutStyles.find(s=>s.id==='cita');
    const col=paragraphStyles.find(s=>s.id==='colofon');
    const copy=({fontFamily,fontSize,lineHeight,color,textAlign,firstLineIndent})=>
      ({fontFamily,fontSize,lineHeight,color,textAlign,firstLineIndent});
    const paragraph=(name,text)=>':::paragraphs{style='+name+'}\n'+text+'\n:::';
    const add=(name,...args)=>rows.push(one(doc,lang+'-'+name,...args));
    const title='# '+heading;
    add('title',title,mm(150));
    add('reduced',title,mm(91));
    add('emphasis','# *'+heading+'*',mm(150));
    add('prefix',title,mm(150),{},{headings:{...headings,
      levels:headings.levels.map(l=>({...l,numberingTemplate:'{1}.'}))}});
    add('link','# ['+heading+'](https://example.org)',mm(150));
    add('narrow-heading','## '+heading+' '+heading+' '+heading,px(160));
    for(const textAlign of ['justify','left','center','right']){
      add('title-'+textAlign,title,mm(150),{},{headings:{...headings,textAlign}});
    }
    const mask={style:'cita'};
    add('quoted',quote,mm(62),mask);
    add('body-quote',quote,mm(62),{},{bodyText:{...bodyText,...copy(q.body)}});
    add('style-quote',paragraph('quote',quote),mm(62),{},{paragraphStyles:[{...q.body,id:'quote'}]});
    add('tail',paragraph('colofon',end),px(356.1));
    add('narrow-tail',paragraph('colofon',end),px(310));
    add('tail-text',end,px(356.1),{},{bodyText:{...bodyText,...copy(col)}});
    add('tail-frame',end,px(356.1),{style:'small'},{calloutStyles:[{id:'small',body:copy(col),padding:q.padding}]});
    for(const [id,change]of Object.entries({
      roman:{italic:false},center:{textAlign:'center'},right:{textAlign:'right'},justify:{textAlign:'justify'},
      nohyph:{hyphenation:false},yeshyph:{hyphenation:true},
    })){
      add('quote-'+id,quote,mm(62),mask,{calloutStyles:[{...q,body:{...q.body,...change}}]});
    }
    for(const [id,change]of Object.entries({
      never:{hyphenation:{enabled:false}},ragged:{hyphenation:{enabled:true,ragged:true}},
      zone:{hyphenation:{enabled:true,ragged:true,zone:px(10)}},greedy:{optimalLineBreaking:false},
      quick:{optimalRagged:false},open:{textAlign:'left'},runt:{avoidRunts:false},
    })){
      const style={bodyText:{...bodyText,...change}};
      add('quote-body-'+id,quote,mm(62),mask,style);
      add('colophon-'+id,paragraph('colofon',end),px(356.1),{},style);
    }
    add('combined',title+'\n\n'+paragraph('colofon',end),mm(150));
  }
  return rows;
}
export function run(p,src,assets){
  capture(p,assets,cases(src.toString().trim().split('\n').map(s=>JSON.parse(s))),
    ['en-title','es-quoted','de-tail','es-combined']);
}
