// Compare project defaults and cast overrides independently of shaping.
import {strict as assert} from 'node:assert';
import {capture,p} from './capture.mjs';
import {plates} from './art.mjs';

const em=value=>({value,unit:'em'}),pt=value=>({value,unit:'pt'});
const color=hex=>({hex});
const overrides={
  lettering:{fontFamily:'  Letter  ',fontSize:pt(15),letterSpacing:em(.05),bold:true,italic:true,
    color:color('#333'),writingMode:'auto',textTransform:'uppercase',maxColumnChars:9.5,doubleDash:true,
    inset:{value:.16,unit:'cm'},dropFinalStop:false,joinSameSpeaker:'connector',strictPlacement:false},
  cast:[{id:'p',color:color('#878879'),fill:color('#fefefe'),fontFamily:'Role',balloonStyle:'thought'},
    {id:'q',balloonStyle:'absent'},{id:'r',fontFamily:'Old'},{id:'r',fontFamily:'Solo',balloonStyle:'free'}],
  balloonStyles:[
    {id:'thought',shape:'wavy',strokeWidth:em(.17),fontFamily:'Dream',letterSpacing:pt(-.1),target:'mouth',double:true},
    {id:'thought',shape:'none'},
    {id:'note',position:'top-end',tail:'invalid',shape:'missing',padding:em(.82),butt:false,italic:false,bold:false},
    {id:'free',fill:color('#aabbcc'),fontScale:1.75,shape:'none',color:color('#eee'),rotate:-17.5,skew:24},
    {id:'tight',position:'bar',target:'face',fontScale:-1,align:'end',textTransform:'bad',tail:'none',
      padding:{value:.15,unit:'rem'},tailWidth:pt(1),wobble:.45,burstPoints:12,burstDepth:.33},
    {id:'sfx',fontFamily:'Overdrive',halo:pt(0),textTransform:'none'}],
};
const variants=[{},
  {lettering:{fontFamily:'   ',writingMode:'bad',joinSameSpeaker:'bar',maxColumnChars:-2,dropFinalStop:'true',lineHeight:0}},
  {lettering:{writingMode:'vertical',joinSameSpeaker:'none',dropFinalStop:true,lineHeight:1.168},balloonStyles:[{id:'sfx',fontFamily:' Dela Gothic One '}]},
  {lettering:{writingMode:'horizontal',italic:true},balloonStyles:[{id:'sfx',bold:false,haloColor:color('#f01')},{id:'shout',fontScale:.925,dash:true}]},
  overrides,
];
const locales=['en','es-CO','ja','zh-CN','zh-TW','zh-Hant-HK','ko','ar','az-Arab','fa','he','az-Cyrl','el','sr-Latn','ru','bn','ff-Adlm'];
function* inputs(){
  for(const {key,views,settings}of plates(p)){
    yield {key,settings,dpi:views[0].dpi};
  }
  for(const [j,locale] of locales.entries())for(const [i,comics]of variants.entries()){
    const writingMode=i===1?'vertical-rl':'horizontal-tb';
    yield {key:'style/'+locale+'/'+i,dpi:[72,96,137.5,216,300][j%5],
      settings:{locale,writingMode,comics,colorPalette:[{id:'sun',value:color('#fead00')}]}};
  }
}

capture('catalogue',inputs(),(_,{settings,dpi},time)=>{
  const {comics:source,locale,writingMode,colorPalette:palette}=settings;
  const resolve=()=>p.resolveComicsConfig(source,locale);
  const c=time('default',resolve);
  const who=new Map(c.cast.map(x=>[x.id,x]));
  const item=[{}, {color:' sun ',font:'  Local '}, {color:'#1B2'}, {color:'none',font:'   '}, {color:'unknown'}];
  const vertical=c.lettering.writingMode==='vertical'||(c.lettering.writingMode==='auto'&&(
    p.comicsLocaleDirection(locale)==='rtl'||writingMode==='vertical-rl'));
  const all=()=>{
    const comics=resolve();
    const make=(style,cast,item)=>p.comicLetteringStyle({style,comics,cast,item,locale,dpi,vertical,palette});
    return {
      vertical,
      em:p.dimensionToPx(comics.lettering.fontSize,dpi),
      inset:p.dimensionToPx(comics.lettering.inset,dpi),
      join:comics.lettering.joinSameSpeaker,strict:comics.lettering.strictPlacement,
      styles:comics.balloonStyles.map(style=>make(style)),
      selected:[...who.values()].flatMap(cast=>item.map((row,i)=>{
        const id=i===2?'note':i===4?'thought':undefined;
        const pick=id=>comics.balloonStyles.find(s=>s.id===id);
        const style=pick(id)??pick(cast.balloonStyle)??pick('speech');
        return {speaker:cast.id,...(id?{id}:{}),item:row,style:make(style,cast,row)};
      })),
    };
  };
  const out=time('resolve',all);
  assert.deepEqual(out,all());
  return out;
});
