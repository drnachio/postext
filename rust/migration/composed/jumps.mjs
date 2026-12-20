// Pin actual 1.x decisions before moving named destinations into the native flow.
import { writeFileSync } from 'node:fs';
import { projectLayout } from './layout-view.mjs';

const px = value => ({value,unit:'px'});
const frame = (name,rule,height=132,width=300,mark=false) => ({
  name,width:px(width),height:px(height),
  ...(rule ? {overflow:{continueIn:rule,mark}} : {}),
});
const page = (template,id,body='',attrs='') =>
  '::::page{template='+template+' id='+id+(attrs?' '+attrs:'')+'}\n'+body+'\n::::';
const box = (slot,text) => ':::frame{slot='+slot+'}\n'+text+'\n:::';
const sections = (prefix,n=8) => Array.from({length:n},(_,i)=>prefix+' '+(i+1)+'.').join('\n\n');
const tale = sections('Story');
const sentence = 'A boat comes back when the wind drops and the tide turns. ';
const aside = box('side','Keep the destination story.');
const gap = page('third','gap',box('extra','Middle sheet.'));
const dest = (content='',attr='') => page('second','b',content,attr);
const first = (text=tale) => page('first','a',box('body',text),'go=b');
const output = frame('body',null,600);
const side = frame('side',null,500);
side.placement = {anchor:{to:'#body',edge:'right-of'},offset:{x:px(12)}};
const extra = frame('extra',null,620);
const input = (key,{source=first(),target=dest(),end='',rule='page:b#body',middle='',frames=[output],mark=false,
                    sender=[frame('body',rule,132,300,mark)]}={}) => ({
  key,markdown:[source,middle,target,end].filter(Boolean).join('\n\n'),resources:[],
  config:{
    pageTemplates:[{id:'first',frames:sender},{id:'second',frames},{id:'third',frames:[extra]}],
    layout:{layoutType:'single'},header:{elements:[]},footer:{elements:[]},bodyText:{hyphenation:{enabled:false}},
  },
});

function cases(rows) {
  return [
    input('short',{source:first('Only a short line.')}),
    input('direct'),
    input('attribute',{rule:'page:{attr.go}#body'}),
    input('bare',{rule:'page:b'}),
    input('missing-frame',{rule:'page:b#gone'}),
    input('later',{middle:gap}),
    input('destination-text',{middle:gap,target:dest(aside),frames:[output,side]}),
    input('occupied-name',{rule:'page:b#side',target:dest(aside),frames:[output,side]}),
    input('chosen',{rule:'page:b#side',frames:[output,side]}),
    input('first-free',{frames:[extra]}),
    input('split',{source:first(sentence.repeat(6))}),
    input('narrow',{source:first(sentence.repeat(6)),frames:[frame('body',null,630,190)]}),
    input('wide',{source:first(sentence.repeat(6)),frames:[frame('body',null,520,530)]}),
    input('spanning',{source:first(sections('Section',17)),frames:[frame('body',null,160)]}),
    input('marked',{mark:true}),
    input('chain',{frames:[frame('body','page:c#extra',138)],end:page('third','c')}),
    input('double',{sender:[frame('body','page:b'),{...side,height:px(132),overflow:{continueIn:'page:b#body',mark:false}}],
      source:page('first','a',box('body',tale)+'\n\n'+box('side',sections('Other'))),frames:[output,side]}),
    input('missing',{rule:'page:absent#body'}),
    input('backwards',{rule:'page:a#body'}),
    input('full',{target:dest(box('body','Already occupied.'))}),
    input('duplicate',{end:dest()}),
    input('unresolved',{rule:'page:{attr.missing}#body'}),
    input('between-flow',{source:'Before.\n\n'+first(),end:'Afterward.'}),
    ...rows.filter(r=>['idml-book-flow-0','idml-reference-0'].includes(r.key)),
  ];
}
export function run(p,src,assets) {
  const inputs=cases(src.toString().split('\n').filter(Boolean).map(s=>JSON.parse(s)));
  const expected=[],times=[];
  for(const {key,config,markdown,resources} of inputs) {
    const build=()=>p.buildDocument({markdown,resources},config);
    const doc=build();
    const layout=projectLayout(p,doc);
    expected.push({key,layout});
    const senders=layout.pages.flatMap(s=>s.frames??[]).filter(f=>f.continuesTo).length;
    console.log(key,layout.pages.length,senders);
    if(['short','later','split','double','idml-book-flow-0'].includes(key)){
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
}
