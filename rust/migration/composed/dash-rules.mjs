// A regular face that needs stroke extension in each region, a face
// with full-bleed dashes, and the original Latin fallback witness.
export const extra = ['Noto Serif JP','Noto Serif SC'];

export const korean={origin:'cache',family:'Noto Sans KR',weight:400,style:'normal',
  file:'noto-sans-kr/400-normal.ttf',sha256:'84e2b8acadd0a01af9f0de6b0a2d29117fb5b0eabd7c2f8353d9d2da0461d5fa'};

export function* cases(pt,margins){
  for(const [font,fontFamily] of ['EB Garamond','Klee One',...extra].entries()){
    for(const region of ['mainland','japan'])for(const vertical of [false,true]){
      for(const [mark,glyph] of [['em','—'],['bar','―']]){
        for(const [size,height] of [[12,16],[17.5,26]]){
          const rows=[['one',glyph],['two',glyph.repeat(2)],['three',glyph.repeat(3)],['many',glyph.repeat(8)]];
          if(size===12&&font>=2)rows.push(['heavy','**'+glyph.repeat(2)+'**'],
            ['link','['+glyph.repeat(2)+'](https://example.org/)'],['tracked',glyph.repeat(4)],
            ['frame',glyph.repeat(5)]);
          for(const [variant,run] of rows){
            const key=[vertical?'v':'h',font,region,mark,height,variant].join('-');
            const literal='中'+run+'中ABC';
            const frame=variant==='frame';
            const markdown=frame?'::::page{template=p}\n'+literal+'\n::::':literal;
            const config={locale:'en',cjk:{region},layout:{layoutType:'single',...(vertical?{writingMode:'vertical-rl'}:{})},
              page:{width:pt(360),height:pt(364),dpi:72,margins},header:{elements:[]},footer:{elements:[]},
              bodyText:{fontFamily,fontSize:pt(size),lineHeight:pt(height),firstLineIndent:pt(0),
                ...(variant==='tracked'?{letterSpacing:pt(0.6)}:{}),textAlign:'left',
                snapToGrid:false,hyphenation:{enabled:false}},
              ...(frame?{pageTemplates:[{id:'p',frames:[{name:'body',flow:true,width:pt(247),height:pt(179)}]}]}:{})};
            const measure=height===16&&variant==='two';
            yield {key,markdown,config,measure};
          }
        }
      }
    }
  }
  // Locale, writing mode, script and selected punctuation region are independent.
  for(const [language,locale,c,region] of [
    ['zh','zh-CN','中','japan'],['ja','ja-JP','中','mainland'],['ko','ko-KR','中','japan'],
    ['autoja','en','の','mainland'],['autoko','en','가','mainland'],['zhkana','zh-TW','の','japan'],
    ['kohangul','ko','가','mainland'],['jakana','ja','の','japan']]){
    for(const vertical of [false,true])for(const [mark,glyph] of [['em','—'],['bar','―']]){
      for(const count of [1,2,5]){
        const key=[vertical?'v':'h',language,mark,count].join('-');
        const markdown='中'+c+glyph.repeat(count)+'中ABC';
        const config={locale,cjk:{region},layout:{layoutType:'single',...(vertical?{writingMode:'vertical-rl'}:{})},
          page:{width:pt(360),height:pt(364),dpi:72,margins},header:{elements:[]},footer:{elements:[]},
          bodyText:{fontFamily:c==='가'?'Noto Sans KR':'Noto Serif JP',fontSize:pt(12),lineHeight:pt(16),
            firstLineIndent:pt(0),textAlign:'left',snapToGrid:false,hyphenation:{enabled:false}}};
        yield {key,markdown,config,measure:count===2&&mark==='em'};
      }
    }
  }
}

export function marks(doc){
  return doc.blocks.flatMap(b=>b.lines.flatMap(l=>(l.segments??[]).filter(s=>/[—―]/u.test(s.text))
    .map(s=>[s.text,s.width,s.inkOffset??0,s.inkScale??1,s.baselineShift??0])));
}
