// Compare legal cuts, the exact excess of an indivisible frame,
// its full source including the fence, and later flow on the sheet.
import assert from 'node:assert/strict';
import {callouts as resources} from './insets.mjs';
import {placed as page} from './statement-pages.mjs';

export function* callouts(sample){
  const base=[...resources(sample)].find(r=>r.key==='insets/image/current/split');
  const picture='::resource{id="lamp"}';
  const lines=n=>Array.from({length:n},(_,i)=>'Line '+(i+1)+'.').join('\n\n');
  function make(name,body,options={}){
    const config=structuredClone(base.config);
    const card=config.calloutStyles[0];
    const {height=175,width=400,min=2,keep=false,title='',preface='Marée.\n\n',columns=false}=options;
    config.page.width.value=width;
    config.page.height.value=height;
    if(columns)config.layout.layoutType='double';
    card.splitMinLines=min;
    card.keepTogether=keep;
    if(options.inner)config.calloutStyles.push({...card,id:'inner'});
    const attrs='type="card"'+(title?' title="'+title+'"':'');
    const markdown=preface+':::callout{'+attrs+'}\n'+body+'\n:::\n\nAfter.';
    const at=markdown.indexOf(options.edit??(body.includes(picture)?picture:body));
    assert(at>=0);
    const resources=body.includes(picture)?structuredClone(base.resources):[];
    if(options.image) resources[0].bitmap.height=options.image;
    if(options.caption) resources[0].caption='A lantern.';
    const key='cuts/'+name;
    const row=sample({key,markdown,resources,config},at,options.insert??'New context.\n\n');
    row.inspectMixed.inspectContent=true;
    return row;
  }
  const short='Before.\n\n'+picture+'\n\nBeyond.';
  const words='A small child follows the harbour road and looks back at the waves. ';
  for(const [key,body,options] of [
    ['alone',picture,{image:160}],['first',picture+'\n\nBeyond.',{image:130}],
    ['last','Before.\n\n'+picture,{image:130}],['middle',short,{}],
    ['two',picture+'\n\n'+picture,{}],['lastTwo',short+'\n\nLast.',{}],
    ['firstTwo','Earlier.\n\n'+short,{}],['caption',short,{caption:true}],
    ['title',short,{title:'The harbour'}],['empty',short,{preface:''}],
    ['giant',short,{image:240}],['emptyGiant',short,{image:240,preface:''}],
    ['nested',':::callout{type="inner"}\n'+short+'\n:::',{inner:true}],
    ['tall',lines(26),{}],['prose',words.repeat(24),{}],
    ['twoLines',lines(2),{height:82,preface:''}],
    ['threeLines',lines(3),{height:93,preface:''}],
    ['oneLine','Inside.',{height:71,preface:''}],
    ['emptyText',':::space{lines=14}',{}],
    ['after',short+'\n\n'+lines(27),{}],
    ['before',lines(25)+'\n\n'+short,{}],
    ['minThree',lines(5),{min:3,height:118}],
    ['minFive',lines(18),{min:5,height:127}],
    ['minOne',short,{min:1}],['exact',short,{height:182.5}],
    ['near',short,{height:182.495}],['below',short,{height:182.48}],
    ['room',short,{height:220}],['double',short,{width:780,columns:true}],
    ['continued',lines(12)+'\n\n'+short,{height:149}],
    ['longAfter',picture+'\n\n'+words.repeat(17),{image:160}],
    ['longBefore',words.repeat(17)+'\n\n'+picture,{image:160}],
  ]){
    for(const keep of [false,true])yield make((keep?'kept/':'flow/')+key,body,{...options,keep});
  }
}

export function placed(doc){
  const state=page(doc),objects=[];
  for(const p of doc.pages)for(const col of p.columns)for(const b of col.blocks){
    if(b.type==='resource'&&!b.hidden)objects.push([p.index,col.index,b.contentIndex,b.bbox]);
  }
  const placement=doc.warnings??[];
  const content=doc.contentWarnings??[];
  return {...state,objects,tables:[],placement,content,
    warnings:[...placement,...content.filter(w=>w.kind==='raggedLine')].map(w=>w.kind)};
}
