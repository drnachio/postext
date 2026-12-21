// Follow a single story across equal or changing frames. Identifiable
// hard lines separate the galley cut from paragraph measurement.
import {capture} from './spacing.mjs';

const px=value=>({value,unit:'px'});
const pos=(x,y)=>({anchor:{to:'container',edge:'top-left'},offset:{x:px(x),y:px(y)}});
const words='From the old windmill the narrow stream runs past the school, through the willows and below the last arch of the bridge.';
const article=[2,6,5,8,6,5,8,6,5,8];
function row(columns,id,lengths,{height=5,route='template',more=34,mark=false,
  single=false,paragraphs=false,prose=false,styled=false,body={},layout={},gap=18,
  first=0,space=0,padding=0,tailWidth=902,available=0}={}){
  const key=columns+'-'+id;
  let line=0;
  let text=lengths.map((n,k)=>prose?(k+1)+' '+words:
    Array.from({length:n},()=> 'Lake '+(++line)).join(paragraphs?'\n\n':'  \n')).join('\n\n');
  if(styled)text=':::paragraphs{style=lake}\n'+text+'\n:::';
  const slot=(name,x,n)=>({name,columns,placement:pos(x,90),columnGap:px(gap),
    width:px(name==='end'?tailWidth:902),height:px(n*42+2*padding+(name==='middle'?available:0)),
    ...(padding?{padding:{top:px(padding),bottom:px(padding),left:px(0),right:px(0)}}:{})});
  const mid=slot('middle',50,height);
  const end=slot('end',first?1902:976,more);
  const chain=[mid];
  chain[0].flow=true;
  const pages=[{id:'p',area:'trim',frames:chain}];
  let markdown='::::page{template=p id=top route=last}\n'+text+'\n::::';
  if(first){
    const start={...slot('start',50,first),flow:true,overflow:{continueIn:'page:{attr.via}#middle',mark:false}};
    pages.unshift({id:'s',area:'trim',frames:[start]});
    markdown='::::page{template=s id=top via=second}\n'+text+'\n::::\n\n::::page{template=p id=second route=last}\n::::';
  }
  if(route==='inline'&&!single){
    mid.next='end';
    chain.push(end);
  }else if(route==='repeat'){
    mid.overflow={continueIn:'next-page',mark};
  }else if(!single){
    end.placement=pos(50,90);end.flow=true;
    const named=route==='page';
    mid.overflow={continueIn:named?'page:{attr.route}#end':'template:q',mark};
    pages.push({id:'q',area:'trim',frames:[end]});
    if(named)markdown+='\n\n::::page{template=q id=last}\n::::';
  }
  return {key,config:{page:{width:px(2940),height:px(2420)},locale:'en',
    layout:{layoutType:'single',...layout},header:{elements:[]},footer:{elements:[]},
    bodyText:{fontFamily:'EB Garamond',fontSize:px(29),lineHeight:px(42),firstLineIndent:px(0),
      textAlign:'left',hyphenation:{enabled:false},...body},
    paragraphStyles:[{id:'lake',firstLineIndent:px(21),marginBottom:px(space)}],
    pageTemplates:pages},resources:[],markdown};
}

export function cases(){
  const data=[];
  for(const columns of [2,3,4]){
    const add=(id,lengths,options)=>data.push(row(columns,id,lengths,options));
    for(let n=1;n<=21;n++)add('series-'+n,[n],{height:4});
    const lake=[3,5,2,6,2,4,7];
    add('chain',[24],{route:'inline'});
    add('divisible',[24],{height:3});
    add('whole',lake,{height:8,single:true});
    add('article',article,{route:'page',height:20,available:17,styled:true});
    add('middle',[5,8,4,8,...article],{route:'page',first:7,height:16});
    add('spacing',lake,{styled:true,space:21});
    add('repeat',lake,{route:'repeat'});
    add('marked',lake,{route:'template',mark:true,height:6});
    add('with-pad',lake,{padding:11});
    add('half-line',lake,{available:21});
    add('prose',lake,{prose:true,body:{textAlign:'justify'}});
    add('new-width',lake,{prose:true,tailWidth:728});
    add('short',lake,{paragraphs:true,gap:48});
    add('styles',lake,{styled:true});
    add('one-line',lake,{layout:{boxChildSplitMinLines:1}});
    add('orphans',lake,{body:{orphanMinLines:4,widowMinLines:3}});
  }
  return data;
}
export function run(p,src,assets){
  capture(p,assets,cases(),['3-article','2-middle','4-series-19','3-spacing']);
}
