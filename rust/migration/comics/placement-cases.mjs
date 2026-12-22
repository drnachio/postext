// Editor controls complementary to the translated page scripts. Coordinates
// are already in page space. Public presets and face files are the same
// ones used by the original painter.
export function* cases(presets){
  const pt=(x,y)=>({x,y});
  const rect=(x,y,width,height)=>({x,y,width,height});
  const points=r=>[pt(r.x,r.y),pt(r.x+r.width,r.y),pt(r.x+r.width,r.y+r.height),pt(r.x,r.y+r.height)];
  const crop=rect(23,16,323,193);
  const a={id:'a',mouth:pt(108,150),head:pt(108,119),visible:true,face:rect(82,102,51,58)};
  const b={id:'b',mouth:pt(242,125),visible:true,face:rect(220,95,52,48)};
  const styles=presets({fontSizePx:15,locale:'en',fontFamily:'Comic Neue',sfxFontFamily:'Bangers'});
  const basic={index:7,polygon:points(crop),bbox:crop,insetPx:6,direction:'ltr',writingMode:'horizontal',
    locale:'en',dpi:96,anchors:[a,b]};
  const line=(i,speaker,text,extras={},style='speech')=>{
    const start=37+100*i;
    return {id:'row/'+i,order:i,kind:'balloon',speaker,text,sourceStart:start,sourceEnd:start+text.length,
      style:styles[style],...extras};
  };
  const make=(key,panel,items,env={})=>({key:'control/'+key,panel:{...basic,...panel},items,env});
  const cap=(i,position)=>line(i,undefined,'The next day…',{kind:'caption',position},'caption');
  const first=line(0,'a','Who goes there?');
  const second=line(1,'b','A friend.');
  yield make('crossing',{anchors:[b,a]},[line(0,'b','Look over there!'),line(1,'a','Where?')]);
  yield make('outside',{anchors:[{...a,visible:false},b]},[first,line(1,'c','At last.',{tailTarget:'end'})]);
  yield make('sides',{direction:'rtl',borderPx:4,limit:rect(29,20,309,172)},
    [line(0,'b','Yes?',{tailTarget:'start',position:'bottom-end'}),line(1,'a','Come in!',{tailTarget:'left'})]);
  yield make('window',{polygon:[pt(40,8),pt(339,36),pt(322,221),pt(10,166)],borderPx:3,limit:crop,trim:rect(35,21,292,175),
    sheet:rect(2,2,395,237),keepOut:[rect(190,72,44,68)],faces:[rect(148,78,42,45)]},
    [cap(0,'top-start'),second,line(2,'a','You are late.',{position:'bottom'})]);
  yield make('foreign',{neighbours:[rect(20,0,320,18)],over:[points(rect(255,24,83,56))],foreign:[rect(133,24,94,58),
    {...rect(35,7,79,71),round:true}],foreignTails:[[pt(140,72),pt(113,131)]],foreignArt:[
      {rect:rect(124,32,55,43),kind:'face',within:points(crop),under:[points(rect(39,44,106,99))]},
      {rect:rect(18,30,110,49),kind:'avoid',within:points(crop),guard:true}]},
    [first,second,line(2,'b','Make it quick.',{breakBorder:true})]);
  yield make('guard',{anchors:[a,{...b,face:rect(137,105,47,45)}],avoid:[{...rect(26,22,295,91),guard:true}],
    softAvoid:[{...rect(36,39,67,81),owner:'b',weight:0.6},{...rect(144,26,125,94),owner:'a'}]},
    [line(0,'a','Which one of you took the key?',{breakBorder:true}),second]);
  yield make('pin',{over:[points(rect(70,80,80,70))]},[line(0,'a','Ouch!',{pin:a.mouth,tailTarget:{...a.mouth}}),second]);
  yield make('effect',{anchors:[a,{id:'sfx',mouth:pt(225,136),visible:true}]},
    [line(0,undefined,'BANG!',{kind:'sfx',rotate:-13,skew:8},'sfx'),{...first,id:'reply',order:1}]);
  yield make('joined',{},[first,line(1,'a','Speak up.',{join:'connector'}),line(2,'a','Now!',{join:'butt'})],{groupBase:19});
  yield make('automatic',{},[first,line(1,'a','A stranger?'),line(2,'b','Stop.',{sizeScale:0.8})],{joinSameSpeaker:'connector'});
  yield make('strict',{polygon:points(rect(23,16,156,76)),bbox:rect(23,16,156,76),limit:rect(24,16,141,74),borderPx:3},
    [line(0,'a','Extraordinary circumstances call for extraordinary measures.'),second],{strictPlacement:true,passes:2});
  const mind=line(0,'a','Could it be…?',{style:{...styles.thought,target:'head'},position:'top'});
  yield make('thought',{},[mind,line(1,'b','Perhaps.',{},'whisper')],{passes:0});
  yield make('authored',{},[{...mind,tailTarget:{...a.head}},line(1,'b','Perhaps.',{},'whisper')],{passes:0});
  yield make('turned',{direction:'rtl',writingMode:'vertical',locale:'ja'},
    [line(0,'a','東京！？',{style:presets({fontSizePx:16,locale:'ja',fontFamily:'Noto Sans JP'}).speech}),
     line(1,'b','Stop.',{writingMode:'horizontal'},'radio')],{mirrored:true});
  yield make('drag',{keepOut:[rect(42,33,119,57)],over:[points(rect(58,38,92,65))],limit:crop},
    [line(0,'a','Look!',{pin:pt(61,56),tailTarget:pt(460,255)}),line(1,'b','**Blue** sky.',{join:false},'inner')]);
  yield make('empty',{},[line(0,'a','   ')]);
  yield make('named',{direction:'rtl'},[line(0,'a','Second',{id:'𝄞',order:2,tail:'none'}),line(1,'b','First',{id:'\ue000',order:2})]);
  yield make('sfx-only',{trim:crop},[line(0,undefined,'SPLASH!',{kind:'sfx',rotate:8,skew:-3,breakBorder:true},'sfx')]);
  yield make('trapped',{anchors:[],avoid:[rect(-10,-5,402,285)],limit:crop},
    [line(0,'c','I tried.',{breakBorder:true}),line(1,'d','And I lost.')]);
  yield make('note',{direction:'rtl'},[line(0,undefined,'The old pier.',{kind:'note',position:'bottom-start'},'note'),cap(1,'top-end')]);
}
