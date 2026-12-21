// Distinguish the language of a document from the scripts actually
// around a number. The period in the colophon of the Arabic atlas is
// the small Latin form in some faces and the Arabic form in others.
export function cases(add,rows,naskh){
  const colophon='فارينيا بلد متخيَّل ابتُكر لهذا الأطلس. النص والخرائط: CC BY 4.0. الخرائط لوحات مولّدة بنماذج الانتشار، وPostext يركّب الحدود والرموز والأسماء.';
  const base={textAlign:'left',kashida:'none'};
  const families=[['naskh',naskh],['plex','Plex Arabic'],['garamond','EB Garamond']];
  for(const [id,family] of families){
    for(const enabled of [true,false]){
      const policy=enabled?{}:{scriptContext:false};
      const mode=enabled?'context':'isolated';
      const style={...base,...policy};
      add(id+'-'+mode+'-atlas',colophon,501.96850393700794,family,{...style,
        fontSize:{value:17.708333333333332,unit:'px'},lineHeight:{value:29.166666666666668,unit:'px'}},'ar',true);
      for(const locale of ['ar','ar-Latn','az-Arab','ks-Aran','en','el','ru','he','zh','hi']){
        add([id,mode,'alone',locale].join('-'),'4.0. 2026 10%',380,family,style,locale);
      }
      for(const direction of ['rtl','ltr']){
        const inputs=[
          ['license','CC BY 4.0. الخرائط'],['license-left','النص CC BY 4.0. الخرائط'],
          ['license-end','الخرائط CC BY 4.0.'],['license-next','النص 4.0. CC BY'],
          ['prefix','4.0. CC BY'],['book','الخرائط 4.0. جديدة'],['year','كتاب 2026 جديد'],
          ['greek','Αθήνα 4.0. الخرائط'],['russian','Книга 4.0. الخرائط'],
          ['punctuation','النص CC ! 4.0.'],['hebrew','ספר 4.0. חדש'],['percent','كتاب 21% off'],
          ['digits','CC BY ٤.٠. الخرائط'],['brackets','Book (2026) كتاب'],
          ['price','كتاب 4.50 € السعر'],['date','نهر CC 10:45. جديد'],
          ['last','CC BY 4.0.'],['chapter','Book 123. Chapter'],
        ];
        for(const [key,text] of inputs) {
          add([id,mode,direction,key].join('-'),text,428,family,style);
          rows.at(-1).config.direction=direction;
        }
      }
      for(const [key,style2] of [['greedy',{}],['best',{optimalLineBreaking:true}],['justified',{textAlign:'justify'}]]){
        for(const width of [185,247,340]){
          add([id,mode,'divided',key,width].join('-'),'كتاب CC BY 4.0. الآن أ–ب في المدينة.',width,family,{...style,...style2});
        }
      }
    }
  }
  for(const row of rows)row.context=true;
}

// The PDF backend takes scriptContext from the VDT segment. A
// display-list word also supplies the text offset and physical origin.
export function locate(line,run){
  let start=0;
  for(const segment of line.segments){
    const end=start+segment.text.length;
    if(start<=run.textStart && run.textStart<end) {
      if(run.textStart+run.text.length>end)throw Error('shaping crossed segment');
      return {script:segment.scriptContext,level:segment.level??(segment.rtl?1:0)};
    }
    start=end;
  }
  throw Error('missing VDT segment');
}

export function neighbours(add,rows,naskh){
  // The closest letter may belong to a script outside the five that
  // select a context. It still stops the search. Include surrogate
  // pairs, inherited marks, a bidi split and an overwide number.
  for(const [label,word] of [
    ['latin','Book'],['greek','Βιβλίο'],['hebrew','ספר'],['cyrillic','Книга'],
    ['arabic','كتاب'],['arab-math','𞸀'],['arab-ext','ࢠ'],['syriac','ܟܬܒܐ'],
    ['devanagari','नदी'],['han','河'],['deseret','𐐀'],['emoji','🔖'],
    ['thai','ก'],['armenian','Գիրք'],['mark','á'],['tatweel','ـ'],
  ])for(const direction of ['ltr','rtl']){
    const style={textAlign:'left',kashida:'none'};
    for(const [caseId,text,width] of [
      ['left','CC '+word+' 4.0. الآن',410],['right','4.0. '+word+' BY',410],
      ['colon',word+' 10:30.',410],['single',word+' 4.0',420],
      ['divide',word+' 4.0. أ–ب',187],['narrow',word+' 12345.6789',92],
    ]){
      add([label,direction,caseId].join('-'),text,width,naskh,style);
      const row=rows.at(-1);
      row.context=true;
      row.config.direction=direction;
    }
  }
}

// Long runs of neutral words (#2558). Keep fixture construction and
// comparison out of the measured build. One sheet avoids page splitting.
export function series(p,add,rows,naskh,smoke){
  for(const key of ['prefix','suffix','isolated','words'])for(const words of [128,512,2048]){
    const body=Array(words).fill(key==='words'?'Book':'4.0').join(' ');
    const markdown=key==='suffix'?body+' CC':'CC '+body;
    add(key,markdown,642,naskh,{textAlign:'left',kashida:'none',scriptContext:key!=='isolated'});
    const {config}=rows.pop();
    config.page.height.value=15600;
    const project=doc=>{
      if(doc.pages.length!==1)throw Error('unexpected page count');
      const lines=doc.blocks.flatMap(b=>b.lines);
      const contexts=lines.flatMap(l=>l.segments).filter(s=>s.scriptContext==='Latn').length;
      if(contexts!==((key==='prefix'||key==='suffix')?words:0))throw Error('unexpected context count');
      return {lines:lines.length,contexts,geometry:lines.map(l=>[l.sourceStart,l.sourceEnd,l.bbox.width])};
    };
    const build=()=>p.buildDocument({markdown},config);
    const reference=project(build()),signature=JSON.stringify(reference),times=[];
    for(let i=smoke?0:-5;i<(smoke?2:101);i++){
      const before=performance.now(),doc=build(),ms=performance.now()-before;
      if(JSON.stringify(project(doc))!==signature)throw Error('unstable geometry');
      if(i>=0)times.push(ms);
    }
    console.log(JSON.stringify({key,words,...reference,times}));
  }
}

// A dominant CJK paragraph gets the cell spacing rules even on an
// Arabic page (#2485). Use the same symbols in a real Han face and
// in the atlas face, where the Han cell intentionally uses .notdef.
export function cells(add,rows,naskh,han){
  for(const [id,family] of [['han',han],['naskh',naskh]])for(const direction of ['ltr','rtl']){
    for(const [label,text] of [
      ['price','本 4.0'],['digits','本 45'],['closure','本 10:30.'],
      ['initial','4.0. 本 GP'],['final','GP 本 4.0'],['month','年月 10 日'],
      ['tight','本10月'],['attached','GP本4.0'],['numbers','日本 10 24'],
      ['repeat','日本 4.0 日本 4.0 日本 4.0'],['comma','日本, 123 年'],
      ['words','GP 4.0 本 GP 24'],['space','GP 本 GP'],['ideographic','本　4.0'],
    ]){
      for(const width of [114,410]){
        const timed=width===410 && ['price','repeat','words'].includes(label);
        add([id,direction,label,width].join('-'),text,width,family,
          {textAlign:'left',kashida:'none'},'ar',timed);
        const row=rows.at(-1);
        row.context=true;
        row.config.direction=direction;
        row.change='25';
      }
    }
  }
}

// Preserve each missing segment level as null. Separately evaluate
// the public bidi API on the unbroken paragraph, then on each line.
// A generated hyphen consumes no UTF-16 units from the next line.
export function directionProof(p,doc,row){
  const par=p.resolveParagraph(row.markdown,row.config.direction,[],
    {arabicNumbers:row.config.direction==='rtl'});
  return doc.blocks.flatMap(b=>b.lines.map(l=>{
    const a=l.sourceStart,b=l.sourceEnd;
    const levels=Array.from(p.lineLevels(par,a,b));
    return {start:a,end:b,text:l.text,inserted:l.hyphenated===true && l.hardHyphen!==true &&
      l.text===row.markdown.slice(a,b)+'-',
      segments:l.segments.map(s=>[s.text,s.level??null,!!s.rtl]),levels,
      visual:p.visualOrder(levels).map(i=>a+i)};
  }));
}

// Letterless words and the pieces at which a word can break (#2557).
export function pieces(add,rows,naskh){
  for(const [id,family] of [['naskh',naskh],['latin','Atlas substitution']]){
    for(const [label,word] of [
      ['price','4.0'],['dash','Book-4.0'],['prefix','4.0-Book'],['year','pre-2001'],
      ['en','Book–4.0'],['em','Book—4.0'],['hyphen','Book‐4.0'],['dot','Book-...'],
      ['long','Book1234.56789'],['both','CC-4.0-BY'],['label','(2026)'],['plain','Book'],
      ['mark','Book,'],['single','Book-'],['compound','Latin-Book'],['arabic','كتاب-4.0'],
    ]){
      for(const context of [true,false])for(const width of [82,124,170,410]){
        const timed=id==='naskh' && context && width===124 && ['price','dash','long'].includes(label);
        add([id,label,context?'on':'off',width].join('-'),'CC '+word+' BY Novum',width,family,
          {textAlign:'left',kashida:'none',scriptContext:context},'en',timed);
        const row=rows.at(-1);
        row.context=true;
        row.config.direction='ltr';
        row.change='ED';
      }
    }
  }
}

// Preserve independent switches controlling discretionary breaks,
// document language, contextual shaping and the optimal breaker.
export function rules(add,rows,naskh){
  for(const [id,family] of [['naskh',naskh],['latin','Atlas substitution']]){
    for(const [label,word] of [
      ['dash','Book-4.0'],['en','Book–4.0'],['em','Book—4.0'],['year','pre-2001'],
      ['prefix','4.0-Book'],['long','Book1234.56789'],['both','CC-4.0-BY'],['range','2025–2026'],
    ]){
      for(const [rule,opt] of [
        ['noDash',{breakAfterDashes:false,breakAfterHyphens:false}],
        ['host',{shapingLanguage:'host'}],
        ['optimal',{optimalLineBreaking:true,textAlign:'justify'}],
        ['ragged',{optimalLineBreaking:true,optimalRagged:true}],
      ])for(const width of [82,124,170,410]){
        const timed=id==='naskh' && width===124 && label==='en';
        add([id,label,rule,width].join('-'),'CC '+word+' BY Novum',width,family,
          {textAlign:'left',kashida:'none',...opt},'en',timed);
        const row=rows.at(-1);
        row.context=true;
        row.config.direction='ltr';
        row.change='ED';
      }
    }
  }
}
