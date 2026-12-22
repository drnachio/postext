// Narrow frames force a distinction between the breaks inside a
// literal example and those in the adjoining East Asian quotation.
export function neighbours(add,body,heading,code){
  const jp={...body,fontFamily:'Noto Serif JP'};
  for(const [name,md] of [
    ['sibling','I read 私の本 and try '+code('echo')+' with it.'],
    ['before','I try '+code('echo')+' then read 私の本 and stop.'],
    ['direct','I read 私の本'+code('echo')+' and will do so.'],
    ['after','I read '+code('echo')+'私の本 and will do so.'],
    ['brackets','I read 「私の本」 and try '+code('echo')+' with it.'],
    ['double','I read 私の本 and try '+code('echo 本')+' with it now.'],
    ['internal','I read '+code('私の本')+' and try '+code('echo')+' with it.'],
    ['cjk','先生の本に'+code('echo')+'と私の名。'],
    ['joint','I read 本 and I try '+code('echo')+' now.'],
    ['plain','I read 私の本 and try echo with it.'],
  ]){
    for(const width of [25,31,37,43,47,51,55,59,63,67,71,79,89,101,113,127,162,326]){
      add('jp-'+name+'-'+width,md,{width,config:{locale:'ja',bodyText:jp},
        measure:width===59&&['sibling','double','cjk','plain'].includes(name)});
    }
  }
  for(const [id,change] of [['upper',{textTransform:'uppercase'}],['small',{smallCaps:true}],['plain',{}]]){
    for(const [key,text] of [['basic','Luz '+code('echo')+' Straße.'],['token','Luz '+code('echo PATH')+' Río.'],
       ['multi','Use '+code('echo')+' and '+code('Café')+' now.']]){
      for(const width of [52,97,320]){
        for(const target of ['head','named']){
          const head=target==='head';
          const config=head?{headings:{...heading,levels:[{...heading.levels[0],...change}]}}:
            {paragraphStyles:[{id:'note',...body,...change}]};
          const markdown=head?'# '+text:':::paragraphs{style=note}\n'+text+'\n:::';
          add([target,id,key,width].join('-'),markdown,{width,config,measure:width===97&&key==='basic'});
        }
      }
    }
  }
  for(const [id,text] of [['blank',' '],['tab','\t'],['zws','\u200b'],['soft','\u00ad'],['nbsp','\u00a0'],['wj','\u2060'],
    ['zws-inner','echo\u200btest'],['soft-inner','echo\u00adtest'],['nbsp-inner','echo\u00a0test'],['mixed','a\u200bb c d']]){
    for(const width of [38,320]){
      add('literal-'+id+'-'+width,'Do '+code(text)+' now.',{width});
    }
  }
}

// The cell breaker treats the inline box as an ideograph for kinsoku.
// Its spacing still depends on the characters at the two label edges.
export function cells(add,body,code,pt){
  const jp={...body,fontFamily:'Noto Serif JP'};
  const key=s=>':chip['+s+']{style=key}';
  const base={locale:'ja',bodyText:jp,chipStyles:[{id:'key',fontFamily:'Noto Serif JP',
    fontSize:pt(8),paddingX:pt(2),paddingY:pt(1),borderWidth:pt(0)}]};
  for(const [name,word,extra] of [
    ['latin',code('echo')],['first',code('echo本')],['last',code('本echo')],
    ['two',code('echo test')],['punct',code('"echo"')],['han',code('私の本')],
    ['latin-label',key('echo')],['han-label',key('私の本')],['first-label',key('echo本')],
    ['last-label',key('本echo')],['number',key('12')],['punct-label',key('!')],
    ['written',' '+code('echo')+' '],['empty',key(' ')],['next',code('echo')+key('本')],
    ['zero',code('echo'),{latinSpacing:{unit:'em',value:0}}],
    ['wide',code('echo'),{latinSpacing:{unit:'em',value:0.5}}],
    ['western',code('"echo"'),{latinSpacingEdge:'western'}],
  ]){
    for(const width of [31,43,51,59,68,85,110,162,326]){
      const config=extra?{...base,cjk:extra}:base;
      const md='先生の本に'+word+'と私の名。';
      add('cell-'+name+'-'+width,md,{config,width,measure:width===59&&
        ['latin','two','latin-label','first-label','wide','zero'].includes(name)});
    }
  }
}

export function previewRows(rows,inputs){
  for(const v of inputs.filter(r=>['code','code-wrap','code-split','reduced','mixed-cells'].includes(r.key))){
    for(const [variant,markdown] of [['old',v.markdown],['edit',v.changed]]){
      const config={...v.config,locale:v.locale};
      rows.push({key:'preview-'+v.key+'-'+variant,config,markdown,measure:false});
    }
  }
}

export function joinedCells(add,body,code,pt,scripts=false){
  const jp={...body,fontFamily:'Noto Serif JP'};
  const mixed=[
    ['hyphen','echo-本'],['pair','本-echo'],['chips','echo-本-echo'],['two','本-echo-本'],
    ['wide','本-本'],['han','本-本 echo'],['mixed','echo 本-echo'],['joined','echo本 私達ok'],
    ['abc','echo-αβ'],['arabic','echo-بغداد'],['arabic-gap','echo بغداد'],['mixed2','echo بغداد test'],
    ['alternating','本 abc 本'],['digit','123-本'],['greek','héllo βηπ'],['accent','e\u0301 éè A'],
    ['dash','先生の本に-\u200b本'],['controls','echo \u00ad'],['control','echo \u200b'],
    ['several','a-b-c-d-e-f-g'],['alpha','本1 西x 0本'],['two-controls','\u200b 本 \u200b'],
  ];
  for(const [name,word] of scripts?mixed:[
    ['hyphen','echo-test'],['split','echo-test hi'],['both','echo test-me'],
    ['multi','echo test echo'],['mixed','echo 本 echo'],['leading',' echo '],
    ['han','本 echo 本'],['digit','echo 12'],['double','echo  test'],
    ['tight','echo-a-b-c'],['accent','echo e\u0301'],['spaced','echo  '],
  ]){
    for(const mode of ['horizontal-tb','vertical-rl']){
      for(const width of [25,31,37,43,51,59,68,85,110,162,326]){
        const config={locale:'ja',bodyText:jp,layout:{layoutType:'single',writingMode:mode}};
        if(mode==='vertical-rl'){
          const margins={top:pt(18),right:pt(18),bottom:pt(18),left:pt(18)};
          config.page={width:pt(364),height:pt(width+36),dpi:72,margins};
        }
        const md='先生の本に'+code(word)+'と私の名。';
        add([mode,name,width].join('-'),md,{config,width,measure:width===59&&
          ['hyphen','both','multi','han'].includes(name)});
      }
    }
  }
}
