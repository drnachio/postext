// Word-breaking controls used by inline-code.mjs --joints.
export function collect(add,body,pt){
  const doi='10.1006/ijhc.2001.0458';
  const address='https://example.org/'+doi;
  const labels={doi,extended:'10.12345/Type-Test?a=3&b=4#sec_2',address,
    plain:'www.example.org/posts/a-b/c.d',ftp:'ftp://example.org/public/edition.pdf',
    secure:'https://foo.bar:8080/a/b?c=one&d=two#end',
    target:'['+doi+'](https://doi.org/'+doi+')',emphasis:'**'+doi+'**',
    styled:'[**'+doi+'**](https://doi.org/'+doi+')',twice:doi+' '+doi,
    french:'https://exemple.fr/ècole/été',lone:'10.1234/abc',other:'10.123/example.pdf',
    join:'country\u2060side',digit:'300\u2009000\u2009000',glue:'300\u202f000\u202f000',
    soft:'coun\u00adtry\u00adside',dash:'1970–2020',date:'2020-06-07'};
  for(const [name,value] of Object.entries(labels)){
    for(const width of [24,36,55,72,95,120,143,199,237]){
      const config={bodyText:{...body,textAlign:'justify'}};
      const measure=['doi','address','target','styled','join','digit','twice'].includes(name)&&width===55;
      add(name+'-'+width,'echo '+value+' now.',{width,measure,config});
      if(width===55||width===120){
        add('frame-'+name+'-'+width,'echo '+value+' now.',{width,frame:true,config,
          measure:width===55&&['doi','target','digit'].includes(name)});
      }
    }
  }
  for(const [key,space] of Object.entries({em:'\u2003',en:'\u2002',thin:'\u2009',narrow:'\u202f',
    figure:'\u2007',hair:'\u200a',medium:'\u205f',wide:'\u3000',ordinary:' ',nbsp:'\u00a0'})){
    for(const width of [28,48,75,140]){
      for(const [name,text,style] of [
        ['plain','red'+space+'blue'+space+'ink',{}],['bold','**red'+space+'blue'+space+'ink**',{}],
        ['digits','300'+space+'000'+space+'000',{}],['greedy','red'+space+'blue'+space+'ink',{optimalLineBreaking:false}],
      ]){
        add('space-'+key+'-'+name+'-'+width,'echo '+text+' now.',{width,config:{bodyText:{...body,textAlign:'justify',...style}}});
      }
    }
  }
}

// Slash candidates in ordinary words and in an overwide remainder (#2561).
// The DOI and URL cases remain part of the original --joints controls.
export function slashes(add,body,dictionary,ragged){
  const words={
    guide:'PDF/UA',book:'PDF/X',title:'ACC/AHA/AAPA',unit:'km/h',pair:'and/or',
    place:'c/Mayor',right:'abc/xy',left:'ab/xyz',both:'abc/xyz',date:'2020/2021',
    value:'101/STD',digit:'CD3/4FE',part:'3DA/4FE',marks:'ab\u0301/xyz',accent:'éto/âge',
    dotted:'pre.v1/step',double:'abc//xyz',url:'https://abc.xyz/paper',fraction:'10/03/2026',
    number:'123/456',series:'Biology/Physics',phrase:'entrada/salida',
  };
  for(const [name,value] of Object.entries(words)){
    const enabled={hyphenation:{enabled:true,locale:'en-us',...(ragged?{ragged:true}:{})}};
    const forms=dictionary||ragged?[
      ['plain',value,enabled],['bold','**'+value+'**',enabled],
      ['off','**'+value+'**',{...enabled,breakAfterSlashes:false}],
    ]:[
      ['plain',value,{}],['bold','**'+value+'**',{}],
      ['optimal','**'+value+'**',{optimalLineBreaking:true,optimalRagged:true}],
      ['off','**'+value+'**',{breakAfterSlashes:false}],
      ['link','['+value+'](https://example.org/ref)',{}],
    ];
    for(const [kind,text,options] of forms){
      for(const width of [25,40,60,90,160]){
        const timed=width===40&&['guide','title','date','phrase'].includes(name)&&kind==='bold';
        const config={bodyText:{...body,optimalLineBreaking:false,...options}};
        add([name,kind,width].join('-'),'echo '+text+' end.',{width,measure:timed,config});
        if(kind==='bold'&&width===40)
          add([name,'frame',width].join('-'),'echo '+text+' end.',{width,frame:true,config,
            measure:name==='guide'});
      }
    }
  }
}

// Ragged dictionary decisions, authored points and the zone between words.
export function zones(add,body,pt){
  const words={
    simple:'editorial production',formatted:'**editorial production**',
    long:'internationalization reproducibility characterization publication',
    repeated:'**typography typography typography typography typography**',
    author:'**edi\u00adtorial publication**',zero:'**edi\u200btorial publication**',
    dash:'**letter-press type**',slash:'**entrada/salida**',
  };
  for(const [name,value] of Object.entries(words))for(const [kind,zone] of [
    ['default',undefined],['zero',pt(0)],['length',pt(12)],['em',{value:3,unit:'em'}],['large',pt(80)],
  ]){
    for(const [method,style] of [
      ['greedy',{optimalLineBreaking:false}],
      ['optimal',{optimalLineBreaking:true,optimalRagged:true}],
      ['justify',{textAlign:'justify',optimalLineBreaking:true}],
    ]){
      for(const width of [40,60,96,118]){
        const timed=kind==='default'&&width===60&&['simple','repeated'].includes(name);
        const config={bodyText:{...body,...style,hyphenation:{enabled:true,locale:'en-us',ragged:true,...(zone?{zone}:{})}}};
        const key=[name,kind,method,width].join('-');
        add(key,'echo '+value+' end.',{width,measure:timed,config});
        if(width===60&&method==='greedy')add('frame-'+key,'echo '+value+' end.',{width,frame:true,config});
      }
    }
  }
}

// Widths around a change of line count, including differences smaller
// than a point from kerning across unused joints and one combining mark.
export function thresholds(add,body){
  const words={marks:'ab\u0301/xyz',both:'abc/xyz',title:'ACC/AHA/AAPA',
    phrase:'entrada/salida',simple:'editorial',shy:'edi\u00adtorial',zws:'edi\u200btorial'};
  const widths=[32,35,36,37,38,38.5,38.60,39,39.6,39.9,40,40.2,40.7,41,42,45,46,48,
    50,53,56,60,62,68,72,78,80,84,84.6,85,86,88,92,96];
  for(const [kind,text] of Object.entries(words))for(const mode of ['greedy','optimal','justify']){
    const optimal=mode!=='greedy';
    const dictionary=kind==='simple'||kind==='phrase';
    const config={bodyText:{...body,textAlign:mode==='justify'?'justify':'left',
      optimalLineBreaking:optimal,optimalRagged:optimal,
      ...(dictionary?{hyphenation:{enabled:true,locale:'en-us',ragged:true}}:{})}};
    for(const width of widths)add([kind,mode,width].join('-'),'echo **'+text+'** end.',{width,config});
  }
}
