// Aligned fields are part of the composed line. Check their positions
// and leaders independently from the line's final bounding box.
import {capture} from './spacing.mjs';

const px=value=>({value,unit:'px'});
const pt=value=>({value,unit:'pt'});
const stop=(position,align='start',extra={})=>({position,align,...extra});
const dots={leader:'.',leaderGap:px(6)};
const price=[stop(px(170),'end',dots),stop(px(400),'decimal')];
const type={fontFamily:'EB Garamond',fontSize:px(32),lineHeight:px(42),
  fontWeight:400,textAlign:'left',firstLineIndent:px(0),hyphenation:{enabled:false}};
const café='Café :tab 12.50';
const list='Coffee :tab 3.25\n\nTea :tab 4.00\n\nWater :tab 5.80';

function menu(key,text,stops=[],o={}){
  const width=o.width??510;
  const tabs={...(stops.length?{tabStops:stops}:{}),...(o.interval?{tabInterval:px(o.interval)}:{})};
  const frame={name:'body',width:px(width),flow:true};
  const frames=[frame];
  const bodyText={...type,...(!o.own?tabs:{}),...o.body};
  const config={locale:o.locale??'en',bodyText,direction:o.rtl?'rtl':'ltr',
    page:{width:px(1620),height:px(2600)},layout:{layoutType:'single',...(o.mode?{writingMode:o.mode}:{})},
    header:{elements:[]},footer:{elements:[]},pageTemplates:[{id:'p',area:'trim',frames}]};
  if(o.receiver){
    frame.next='tail';frame.height=px(84);
    frames.push({name:'tail',width:px(o.receiver),height:px(1750),
      placement:{anchor:{to:'container',edge:'top-left'},offset:{x:px(555),y:px(0)}}});
  }
  if(o.group){
    config.paragraphStyles=[{id:'entry',name:'Entry',...type,...(o.own?tabs:{}),...o.group}];
    text=':::paragraphs{style=entry}\n'+text+'\n:::';
  }
  if(o.panel){
    config.calloutStyles=[{id:'menu',body:{...type,...(o.own?tabs:{}),...o.panel}}];
    frame.style='menu';
  }
  return {key,config,resources:[],markdown:'::::page{template=p}\n'+text+'\n::::'};
}

export function cases(src){
  const old=src.toString().trim().split('\n').map(s=>JSON.parse(s)).find(v=>v.key==='idml-reference-1');
  const imports=structuredClone(old);
  imports.key='idml-stops';
  const page=imports.config.pageTemplates.find(t=>t.id==='page-4');
  page.frames=page.frames.filter(f=>f.name==='t7');
  imports.config.pageTemplates=[page];
  imports.markdown='::::page{template="page-4" id="p4"}\n'+imports.markdown.slice(imports.markdown.indexOf(':::frame{slot="t7"}'));
  return casesWithPrice(imports);
}

// The session corpus carries only the imported excerpt from the pinned input.
export function casesWithPrice(imported){
  const all=[];
  for(const a of ['start','decimal','center','end']){
    const make=(key,text=café,at=px(361),style={},o={})=>
      all.push(menu(a+'-'+key,text,[stop(at,a,style)],o));
    make('tea','Tea :tab 1.50');
    make('comma','Café :tab 12,50',px(359),{}, {locale:'es'});
    make('custom','Milk :tab 12:60','70%',{decimalChar:':'});
    make('literal','Figs\t6.50',px(298),dots);
    make('group','Figs :tab 6.50',px(298),dots,{own:true,group:{}});
    make('panel','Figs :tab 6.50',px(298),dots,{own:true,panel:{}});
    make('inherit',café,px(235),dots,{group:{}});
    make('dots',café,'78%',dots);
    make('spaced',café,'80%',{leader:'. '});
    make('dash',café,'70%',{leader:' – ',leaderGap:px(12)});
    make('rule',café,px(360),{leader:'rule'});
    make('begin',':tab 10.00',px(321),dots);
    make('blank','Name :tab',px(360),{leader:'rule'});
    make('weight','**Coffee** :tab *EUR* 3.40',px(395),dots);
    make('no-separator','Tea :tab two bags',px(385));
    make('end','Tea :tab 4.50','end',dots);
    make('tall','Drawing paper :tab A4',px(320),dots,{body:{firstLineIndent:px(43)}});
    make('narrow','Summer in Paris :tab 18.00',px(175),dots,{width:250});
    make('first-wide','Cup :tab All the hills of the valley',px(155),dots,{width:223});
    make('over','Going back through the small towns :tab 25.60',px(245),dots,{width:249});
    make('rtl','عسل :tab 32.10',px(386),dots,{rtl:true,locale:'ar',body:{fontFamily:'Open Sans'}});
    make('right',café,px(337),dots,{body:{textAlign:'right'}});
    make('center',café,px(332),dots,{body:{textAlign:'center'}});
    make('justify','Oil :tab A little more of the olives from the end of the spring.',px(168),{},
      {body:{textAlign:'justify'}});
    make('through',list,'65%',dots,{receiver:420});
    make('forced','Tea :tab 2.00  \nCoffee :tab 4.90',px(328),dots);
  }
  const add=(...args)=>all.push(menu(...args));
  add('mix-price','Name :tab Price :tab 12.50',price);
  add('mix-spanish','Name :tab Price :tab 12.50',price,{locale:'es',group:{},own:true});
  add('mix-sort','O :tab R :tab K',[stop(px(300)),stop(px(150))]);
  add('mix-used','O :tab R :tab K',[stop(px(260),'end'),stop(px(260),'center')]);
  add('mix-skip','Over the river :tab $15',[stop(px(64)),stop(px(360),'end')]);
  add('mix-extra','A :tab B :tab C',[stop(px(130))]);
  add('mix-interval','A :tab B :tab C',[stop(px(130))],{interval:90});
  add('mix-none','A :tab B :tab C');
  add('literal-none','Apples\tand\toranges');
  add('literals','Apples\t\t4.80',[stop(px(380),'end')]);
  add('plain-interval','A\tB\tC',[],{interval:64});
  add('paragraph-tabs','A :tab B :tab C',price,{own:true,group:{}});
  add('one-off','John :tab{at=70% align=end leader="." gap=6px} 35');
  add('one-currency','Cake :tab{at=9em align=decimal decimal=","} 12,50');
  add('one-replace','Milk :tab{at=2in align=start} 3.29',price);
  add('one-end','A :tab{at=end align=end leader=rule} 8.00');
  add('one-relative','Cloth :tab{at=70mm align=center} sample',[],{width:1118});
  add('one-touch','Tea:tab{at=10em align=end leader="·"}4.00');
  add('one-blank',':tab{at=end leader=rule}');
  add('one-soft','São João :tab{at=end align=end leader=". "} 9,30');
  add('name-attr','A :tab B :tab C',price,{group:{tabStops:[stop(px(250))]}});
  add('style-interval','Tea :tab 9',price,{group:{tabStops:[],tabInterval:px(90)}});
  add('inline-note','[Café](https://example.org) :tab 12.50',[stop(px(410),'end',dots)]);
  add('vert-rl','Tea :tab 4.20',price,{mode:'vertical-rl'});
  add('vert-literal','Tea\t4.20',price,{mode:'vertical-rl'});
  add('vert-multiple','Tea :tab and :tab honey',price,{mode:'vertical-rl'});
  add('vert-words','品名 :tab 値段',price,{mode:'vertical-rl',locale:'ja'});
  add('rule-interval','Tea :tab 4.50',[stop('end','end',{leader:'rule',leaderGap:pt(1)})]);
  add('initial','Name :tab Price :tab 12.50',[stop(pt(120),'end',{leader:'.'}),stop(pt(200),'decimal')],
    {locale:'es',group:{fontSize:pt(12),lineHeight:pt(14.4),dropCap:{lines:2}},own:true,interval:150,width:910});
  all.push(imported);
  const items=Array.from({length:40},(_,i)=>(i+1)+' bags :tab EUR :tab '+(i+1)+'.50').join('\n\n');
  add('table-40',items,price);
  return all;
}

export function details(layout,doc){
  const blocks=new Map(doc.blocks.map(b=>[b.id,b]));
  for(const page of layout.pages){
    for(const frame of page.frames??[]){
      frame.fields=[];
      const lines=frame.content.flatMap(f=>blocks.get(f.id)?.lines??[]);
      for(const [row,line] of lines.entries()){
        let x=0;
        for(const [i,s] of (line.segments??[]).entries()){
          if(s.tab){
            const next=line.segments[i+1];
            const leader=next?.leader;
            const after=leader&&line.segments[i+2]?.labelTab?line.segments[i+2].width:0;
            const end=x+s.width+(leader?next.width+after:0);
            frame.fields.push({row,at:s.tab.at,align:s.tab.align,x,end,
              ...(leader?{leader:[leader,next.text,x+s.width,next.width]}:{})});
          }
          x+=s.width;
        }
      }
    }
  }
  layout.tabNotes=layout.warnings.filter(w=>w.kind==='tabInVerticalText').map(w=>[w.sourceStart,w.sourceEnd]);
}
export function run(p,src,assets){
  capture(p,assets,cases(src),['start-tea','decimal-comma','end-narrow','mix-price','table-40'],details);
}
