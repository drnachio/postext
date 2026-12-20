// An authored spread has one assignment and two physical views. Follow
// its unread tail across the fold into a separate continuation design.
import { capture } from './spacing.mjs';

const px=value=>({value,unit:'px'});
const place=(x,y)=>({anchor:{to:'container',edge:'top-left'},offset:{x:px(x),y:px(y)}});
const frame=(name,x,y,width,height,extra={})=>({
  name,width:px(width),height:px(height),placement:place(x,y),...extra,
});
const origin=(name='body',x=1300,options={})=>frame(name,x,146,622,126,{
  overflow:{continueIn:'template:q',mark:false},...options,
});
const end=(name='body',width=570,height=168,extra={})=>frame(name,112,85,width,height,extra);
const sheet=(frames,extra={})=>({id:'q',area:'trim',frames,...extra});
const tail=sheet([end()]);
const series=(n,stem='Line')=>Array.from({length:n},(_,i)=>stem+' '+(i+1)).join('  \n');
const fence=(key,value)=>':::frame{slot='+key+'}\n'+value+'\n:::';
function control(key,body,frames,{target=tail,settings={},config={},another=[],prefix='',suffix=''}={}){
  return {key,markdown:prefix+'::::page{template=p spread}\n'+body+'\n::::'+suffix,resources:[],config:{
    page:{width:px(1000),height:px(1400)},layout:{layoutType:'single'},
    header:{elements:[]},footer:{elements:[]},bodyText:{fontFamily:'EB Garamond',
      fontSize:px(32),lineHeight:px(42),firstLineIndent:px(0),textAlign:'left',hyphenation:{enabled:false}},
    pageTemplates:[{id:'p',spread:true,area:'trim',frames,...settings},target,...another],...config}};
}
const simple=(key,n,x,first={},options={})=>control(key,fence('body',typeof n==='number'?series(n):n),[
  origin('body',x,first)],options);
const linked=(key,n,x,y,options={})=>control(key,fence('body',typeof n==='number'?series(n):n),[
  frame('body',x,146,425,126,{next:'next'}),origin('next',y)],options);
const across={crossGutter:true};
const rhs=1280;
const lhs=106;
const bird='A falcon looks across the valley. Café by the river. 🐦 And a swift flies under the bridge. ';
const story=bird.repeat(5).trim();
const columns=sheet([end('one',381,210,{flow:true,next:'two'}),frame('two',546,85,381,210,
  {overflow:{continueIn:'template:q',mark:false}})]);
const variants={verso:{frames:[{name:'body',placement:place(232,155)}]}};
const item=(k,l,t)=>control(k,fence('left',series(l,'A'))+'\n\n'+fence('body',series(10,'B')),
  [origin('left',lhs),origin()],{target:t});
const next={overflow:{continueIn:'next-page',mark:false}};
const redirect={settings:{overflowTemplate:'q'}};
const marks={overflow:{continueIn:'template:q',mark:'Next',fromMark:'Previous'},height:px(210)};
const marked={target:sheet([end('body',562,252)])};
const rtl={config:{direction:'rtl'}};
function fromSingle(key,x,prefix='',rtl=false){
  const c=simple(key,14,92,{},{
    prefix,target:sheet([end('note',500,289,{placement:place(x,53),...across,flow:true})],{spread:true}),
    config:rtl?{direction:'rtl'}:{},
  });
  c.markdown=c.markdown.replace('template=p spread','template=p');
  c.config.pageTemplates[0].spread=false;
  return c;
}
function alternating(key,x=108,n=23,second={}) {
  const part=(name,id)=>({name,overflow:{continueIn:'template:'+id,mark:false}});
  const target=sheet([end('middle',524,168,part('middle','r'))]);
  const final={id:'r',area:'trim',spread:true,frames:[
    frame('first',x,92,441,168,{...across,...part('first','q'),...second})]};
  return simple(key,n,rhs,{}, {target,another:[final]});
}
function cases(){
  return [
    ...[1,3,4,7,8,11,19].flatMap(n=>[simple('left-'+n,n,lhs),simple('right-'+n,n,rhs)]),
    ...[570,689,762].map(x=>simple('fold-'+x,12,x,across)),
    simple('clear',10,671,{}, {settings:{gutter:px(84)}}),
    simple('default',14,lhs,next,redirect),
    simple('repeat',14,rhs,next),
    simple('missing',12,lhs,{overflow:{continueIn:'template:absent'}}),
    simple('small',11,lhs,{}, {target:sheet([end('body',520,22)])}),
    simple('collapsed',9,rhs,{height:px(28)}),
    simple('marked-left',15,lhs,marks,marked),simple('marked-right',15,rhs,marks,marked),
    simple('marked-crossing',15,659,{...across,...marks},marked),
    simple('narrow',story,lhs,{}, {target:sheet([end('body',387,294)])}),
    simple('wide',story,rhs,{}, {target:sheet([end('body',807,168)])}),
    simple('side',18,rhs,{}, {target:sheet([end()],{variants})}),
    simple('left-rtl',11,lhs,{},rtl),simple('right-rtl',11,rhs,{},rtl),
    simple('other-binding',11,lhs,{}, {config:{page:{width:px(1000),height:px(1400),binding:'right'}}}),
    simple('facing-target',14,rhs,{}, {target:sheet([end()],{spread:true})}),
    simple('again',13,rhs,{overflow:{continueIn:'template:p',mark:false}}),
    simple('between',8,rhs,{}, {prefix:'Before.\n\n',suffix:'\n\nAfter.'}),
    linked('chain-right',19,1034,1463),linked('chain-left',19,1523,126),
    linked('chain-fold',19,142,628),linked('to-columns',28,1034,1463,{target:columns}),
    linked('magazine',story,1034,1463,{target:columns}),
    item('two-requests',7,sheet([end(),frame('left',695,92,218,252)])),
    item('conflict',9,tail),
    fromSingle('from-sheet',119),fromSingle('from-sheet-crossing',846),
    fromSingle('from-recto',1316,'Before.\n\n'),
    fromSingle('from-sheet-rtl',1142,'',true),
    alternating('alternate'),alternating('alternate-right',1223),alternating('alternate-crossing',746),
    alternating('alternate-rotated',774,15,{rotate:-6}),
    simple('right-mark-page',14,rhs,{...marks,overflow:{continueIn:'template:q',
      mark:'See page {page}',fromMark:'From {page}'}},marked),
    simple('left-mark-page',14,lhs,{...marks,overflow:{continueIn:'template:q',
      mark:'See page {page}',fromMark:'From {page}'}},marked),
  ];
}
export function run(p,src,assets){
  capture(p,assets,cases(),['right-19','narrow','magazine']);
}
