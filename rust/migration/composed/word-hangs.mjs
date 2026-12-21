// An ideographic space can be the last character of a plain line.
// Include ink, advance, source ownership and the two edges of the gap.
export function collect(add,body){
  for(const [sample,value] of [
    ['plain','red　blue　ink'],['digits','300　000　000'],['bold','**red　blue　ink**'],
    ['double','red　　blue　ink'],
  ])for(const width of [28,48,58,75,140]){
    for (const textAlign of ['justify','left','right','center']){
      for(const optimal of [true,false]){
        const key=[sample,width,textAlign,optimal?'best':'greedy'].join('-');
        const config={bodyText:{...body,textAlign,optimalLineBreaking:optimal}};
        const measure=textAlign==='justify'&&width===48;
        add(key,'echo '+value+' now.',{config,width,measure});
        if(measure)add('frame-'+key,'echo '+value+' now.',{config,width,frame:true,measure:optimal});
      }
    }
  }
  for(const width of [28,48,75,140]){
    for(const textAlign of ['left','justify']){
      const config={bodyText:{...body,textAlign,fontFamily:'Noto Serif JP'}};
      add('cjk-'+textAlign+'-'+width,'日本語　日本語', {width,config});
    }
  }
}
export function geometry(p,doc,source){
  const stops=[],hits=[],highlights=[];
  for(let i=source.indexOf('　');i!==-1;i=source.indexOf('　',i+1)){
    for(const [at,affinity]of [[i,'downstream'],[i+1,'upstream']]){
      const e=p.caretRect(doc,at,{affinity});
      if(!e){stops.push(null);hits.push(null);continue;}
      const x=(e.from.x+e.to.x)/2,y=(e.from.y+e.to.y)/2;
      stops.push([x,y]);
      hits.push(p.caretAt(doc,e.pageIndex,x,y)?.offset??null);
    }
    highlights.push(p.rangeRects(doc,{start:i,end:i+1}).map(({rect:r})=>[r.x,r.y,r.width,r.height]));
  }
  return {stops,hits,highlights};
}

// Extended #2543 sweep. Include a final Markdown trim and columns
// narrower than a word. Keep the 176 original probes independent.
export function edges(add,body){
  const samples=[
    ['base','echo red　blue　ink now.'],['long','echo countrywide　blue　overrun now.'],
    ['closed','echo red　 now.'],['before','echo 　red　blue ink now.'],
    ['end','echo red　'],['left','　echo red　blue ink now.'],
    ['close','a great　word.'],['duo','a great　　word.'],['mix','the **great**　word.'],
    ['em','a　b　c　d　e　f　g　h　i　j'],['single','red　blue'],['shy','echo coun\u00adtry　blue now.'],
  ];
  const widths=[18,23,26,32,36,39,42,45,49,52,54,59,64,69,76,80,85,96,115,126,150];
  for(const [sample,value] of samples)for(const width of widths){
    for(const optimal of [true,false]){
      for(const textAlign of ['justify','right']){
        const key=[sample,width,textAlign,optimal?'best':'greedy'].join('-');
        add(key,value,{width,config:{bodyText:{...body,textAlign,optimalLineBreaking:optimal}}});
      }
    }
  }
}

// Keep the glyph chosen for an ideographic space even when a
// discretionary break is carried inside the same word.
export function divisions(add, body) {
  const sources = {
    near: 'one re\u00adturn　red now.',
    following: 'one red　re\u00adturn now.',
    twice: 'one a\u00adbove\u00adboard　red now.',
    repeat: 'one re\u00adturn　　red now.',
    strong: 'one **re\u00adturn　red** now.',
    hidden: 'one re\u200bturn　red now.',
    tail: 'one re\u00adturn　red　ink now.',
    wide: 'one ground　　red now.',
    mark: 'one ground　　re\u00adturn now.',
    vowel: 'one **ground　　red** now.',
  };
  for (const [sample, source] of Object.entries(sources)) {
    for (const width of [18, 23, 26, 32, 36, 45, 49, 59, 64, 76, 93, 115]) {
      for (const optimal of [true, false]) {
        for (const textAlign of ['justify', 'right']) {
          const key = [sample, width, textAlign, optimal ? 'best' : 'greedy'].join('-');
          const config = { bodyText: { ...body, textAlign, optimalLineBreaking: optimal } };
          const measure = width === 64 && optimal && textAlign === 'justify';
          add(key, source, { width, config, measure });
        }
      }
    }
  }
}
