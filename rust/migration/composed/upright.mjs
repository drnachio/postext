// Vertical cell observations for #2574. Check the same strings across
// regions. The upright suffix ends before the sideways anchor ABC.
const families=['Klee One','Noto Serif JP','Noto Serif SC','Zen Maru Gothic'];
const examples={
  han:'書日本漢字',kana:'のはカナの',small:'ぁぃっぉゃヵュッ',sound:'ガがソー々',
  brackets:'「本」『書』（語）',double:'〈日〉《本》【語】',quotes:'“日”‘本’',
  corner:'文、字。日，本．',exclaim:'本！日？',colon:'文：国；',
  dots:'日…本‥中',middle:'文・字·中',wave:'本〜日',squares:'㌔㍻',
  mixed:'の12月とx',forced:':upright[xyz]の',forcedMark:':upright[の（！）]の',
  tcy:':tcy[12]の',bold:'**の本**の',link:'[の本](https://example.org/)の',
  ruby:'{先生|せん|せい}の本',tracked:'のはカナの'
};

// Compare complete and decomposed cells, narrow number and punctuation
// groups, explicit choices and source-preserving substitutions.
function companions(font) {
  const values={
    acute:':upright[é]の',decomposed:':upright[e\u0301]の',ligature:':upright[fi]の',
    full:'の！？本',reversed:'の？！本',doubleBang:'の！！本',doubleAsk:'の？？本',
    half:'の!?本',triple:'の！！！本',latin:'のWow!?本',explicit:':tcy[！？]の',
    single:'の1本',tripleNumber:'の123本',word:'のa12b本',aside:'の:sideways[12]本',
    sides:'の（本）「語」',mixed:'の「本」？！12本',emphasis:'の**12**本'
  };
  if(font===1||font===2){
    values.voiced='がのと';
    values.two='か\u3099のと';
  }
  return values;
}

export function* cases(pt,margins,extra=false){
  for(const [font,fontFamily] of families.entries()){
    for(const [mode,region,locale] of [
      ['h','japan','ja'],['v','japan','ja'],['v','mainland','zh'],['v','taiwan','zh-TW']
    ]){
      const samples=extra?companions(font):{...examples};
      if(!extra&&mode==='v'&&region==='japan'){
        Object.assign(samples,{large:'日本の本',frame:'の本',accent:':upright[e\u0301]の',outline:'の'});
        if(font<2)samples.nonbmp='𠮷の𠀋';
        if(font===1||font===2){
          samples.combining='か\u3099のと';
          samples.spaced='本～文〰字⋯日‧国';
          samples.repeated='音……楽';
        }
      }
      for(const [name,payload] of Object.entries(samples)){
        const key=[mode,font,region,name].join('-');
        const large=['large','han','small','corner','forced','outline'].includes(name);
        const frame=name==='frame';
        const text='中'+payload+'中ABC';
        const markdown=frame?'::::page{template=p}\n'+text+'\n::::':text;
        const config={locale,cjk:{region,uprightDigits:2},layout:{layoutType:'single',
          ...(mode==='v'?{writingMode:'vertical-rl'}:{})},
          page:{width:pt(360),height:pt(364),dpi:72,margins},header:{elements:[]},footer:{elements:[]},
          bodyText:{fontFamily,fontSize:pt(large?17.5:12),lineHeight:pt(large?26:16),
            firstLineIndent:pt(0),textAlign:'left',snapToGrid:false,hyphenation:{enabled:false},
            ...(name==='tracked'?{letterSpacing:pt(1.25)}:{})},
          ...(frame?{pageTemplates:[{id:'p',frames:[{name:'body',flow:true,width:pt(247),height:pt(179)}]}]}:{})};
        const measure=region==='japan'&&(extra?mode==='v'&&['full','acute','word','half'].includes(name):
          name==='kana'||mode==='v'&&['large','forced','link','tracked'].includes(name));
        yield {key,markdown,config,measure};
      }
    }
  }
}
