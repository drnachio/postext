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
