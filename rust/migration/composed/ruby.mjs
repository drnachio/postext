// The same reading can reserve space or fit inside the base. Keep plain
// siblings, neighbouring punctuation and the original source spellings.
export const timed = ['base', 'group', 'long', 'vertical-per-char', 'vertical-manual'];

const px = value => ({value,unit:'px'});
const pt = value => ({value,unit:'pt'});
const em = value => ({value,unit:'em'});
const frames = (text, width, vertical, extra) => {
  const {bodyText, ...config} = extra;
  return {
    markdown:'::::page{template=p}\n:::frame{slot=body}\n'+text+'\n:::\n::::',
    resources:[],
    config:{
      page:{width:pt(650), height:pt(750), dpi:144,
        margins:{top:pt(12),bottom:pt(12),left:pt(12),right:pt(12)}},
      pageTemplates:[{id:'p',frames:[{name:'body',width:px(width),height:px(920)}]}],
      layout:{layoutType:'single', writingMode:vertical?'vertical-rl':'horizontal-tb'},
      locale:'ja-JP',
      header:{elements:[]},footer:{elements:[]},
      bodyText:{fontFamily:'Noto Serif JP',fontSize:px(40),lineHeight:px(68),textAlign:'left',
        firstLineIndent:px(0),hyphenation:{enabled:false},...bodyText},
      ...config,
    }
  };
};

export function controls(original) {
  const requests=[];
  for(const vertical of [false,true]){
    const add=(name,text,measure=248,extra={})=>requests.push({
      key:(vertical?'vertical-':'')+name,...frames(text,measure,vertical,extra),
    });
    const simple='今日は東京へ行きました。';
    const group='今日は:ruby[東京]{rt="とうきょう" group}へ行きました。';
    add('base',simple);
    add('group',group);
    add('wide',group,710);
    add('tight',group,180);
    add('group-kanji','昨日:ruby[東京]{rt="とうきょう" group}駅へ行きました。',204);
    add('small','私の{先生|し}が書いた本です。');
    add('narrow','{本|ほん}を見た。',72);
    add('ascii',':ruby[ABC]{rt="alphabet" group} followed by a word.',211);
    add('accent',':ruby[Á]{rt="albero"}More of the same words.',190);
    add('quotes','「{私|わたし}の本です。」',168);
    add('punctuation','今日、{明日|あした}、昨日。',190);
    add('per-char','あの{先生|せん|せい}に会った。',188);
    add('adjacent','{山|やま}{川|かわ}で{本|ほん}を見つける。',198);
    add('under',':ruby[先生]{rt="せんせい" pos="under"}と話す。',160);
    add('no-overhang',group,204,{cjk:{ruby:{overhang:'none'}}});
    add('any-overhang',group,204,{cjk:{ruby:{overhang:'any'}}});
    add('center',group,204,{cjk:{ruby:{align:'center'}}});
    add('start','今日は{先生|し}に会う。',222,{cjk:{ruby:{align:'start'}}});
    add('large',group,216,{cjk:{ruby:{fontSize:em(.65)}}});
    add('tracking',':::paragraphs{style=spaced}\n'+group+'\n:::',220,
        {paragraphStyles:[{id:'spaced',name:'Spaced',letterSpacing:px(1.5)}]});
    add('kana-spacing','あ:ruby[東京]{rt="とう きょう" mode=jukugo align=start}の話。',158);
    add('mono','あ:ruby[東京]{rt="とう|きょう" mode=mono}の話。',158);
    add('word-split','あ:ruby[東京]{rt="とう きょう" mode=jukugo}へ。',95);
    add('linked','この[{学|まな}び](https://example.net/)を読む。',148);
    add('zhi','此:ruby[紅]{rt="ㄏㄨㄥˊ"}樓。',164,{locale:'zh-TW',bodyText:{fontFamily:'Noto Serif SC'}});
    add('aligned','名前:tab {先生|せんせい}へ。',205,
        {bodyText:{tabStops:[{position:'75%',align:'end',leader:'.'}]}});
    add('strong','**先に**{先生|せんせい}から聞きました。',211);
    add('broken','{東京|とうきょう}へ  \n{京都|きょうと}から。',169);
    add('zh','此{莊|zhuāng}也，{紅樓|hóng|lóu}夢。',181,{locale:'zh-CN'});
    add('en','Water in :ruby[Tokyo]{rt="とうきょう"} today.',211,{locale:'en-US'});
    add('long',(group+'あの{先生|せん|せい}に会った。').repeat(5),482,
        {bodyText:{textAlign:'justify'}});
    add('autodigits','明日は12月31日です。',199);
    add('manual','明日は:tcy[123]月:tcy[31]日です。',199);
    add('upright','文字:upright[ABC]の本です。',175);
    add('sideways','文字:sideways[本ABC]の本です。',190);
    add('mixed','{東京|とうきょう}は:tcy[123]月に:upright[AB]。',232);
    add('over-tight','{読|よ}みもの',139,{bodyText:{lineHeight:px(42)}});
    add('partial','山{川|かわ}と木。',119);
    add('kana-size','この{東京|とうきょう}です。',188,{cjk:{ruby:{smallKana:'full'}}});
    add('prose','書く。{東京|とうきょう}だ。',164);
    add('numbers','次は:tcy[1234]と:tcy[56]です。',128);
    add('kanji','{雨|あめ}です。',88);
    add('syllable','{夜|よ}の{星|ほし}と山。',116);
    add('short-base','{先生|し}と明日。',112);
    add('space','{本|ほん} {日|ひ}を書いた。',143);
    add('fraction','あの:ruby[本]{rt="ほんとう" align="start"}が。',130);
    add('alternative','{国|くに}のお話。',135,{cjk:{ruby:{position:'under',fontFamily:'Noto Sans JP'}}});
    add('annotation','春は{桜|さくら}の季節。',200,{cjk:{ruby:{color:{model:'hex',hex:'#805030'}}}});
    add('hyphen','{日|ひ} internationally.',161,{locale:'en-US',bodyText:{hyphenation:{enabled:true}}});
    add('scale','今年は{桜|さくら}が早い。',179,{cjk:{ruby:{fontSize:px(17.25)}}});
    add('en-explicit','These :ruby[Cities]{rt="SEE-tees"} are new.',183,{locale:'en-US',bodyText:{fontFamily:'EB Garamond'}});
    add('word','{今日|きょ|う}から{明日|あ|した}へ。',145);
    add('justified','明日{東京|とうきょう}へ行ってきます。',211,{bodyText:{textAlign:'justify'}});
    add('centered',group,209,{bodyText:{textAlign:'center'}});
    add('dots','先に:dots[東京]{style="sesame"}で読む。',201);
    add('combine-mark','{本|ほん}A\u0301と:tcy[47]人です。',208);
    add('wide-scalar','𠮷{本|ほん}を読む。',124);
  }
  const input=original.toString().trimEnd().split('\n').map(l=>JSON.parse(l));
  const source=input.find(row=>row.key==='idml-reference-1').markdown.split('\n').find(l=>l.startsWith(':ruby'));
  if(!source)throw Error('Missing reference paragraph');
  requests.push({key:'import-text',...frames(source,425,false,{locale:'es-ES',
    bodyText:{fontFamily:'EB Garamond',fontSize:px(50),lineHeight:px(60),hyphenation:{enabled:true}}})});
  return requests.map(row=>JSON.stringify(row)+'\n').join('');
}

// Preserve the entire 1.x segment view in addition to the public line
// projection. A line break alone cannot prove that the reading was painted.
export function observe(p,{key,doc}) {
  const lines=doc.blocks.flatMap(b=>b.lines.map(l=>[l.text,l.segments]));
  const paint=doc.pages.flatMap(s=>p.pageDisplayList(doc,s.index).items)
    .filter(i=>i.kind==='text').flatMap(i=>i.lines.flatMap(l=>l.runs.filter(r=>r.ruby||r.tcy||r.orientation)));
  return {key,lines,paint};
}
