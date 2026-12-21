// Distinguish the last character, any closing marks, and the block edge.
export function collect(add,body,code){
  const suffixes={none:'',gap:' ',two:'  ',tab:'\t',ideo:'　',many:' 　\t　',em:'\u2003',nbsp:'\u00a0'};
  const examples={plain:'echo red',strong:'echo **red**',link:'echo [red](https://example.org)',
    code:'echo '+code('red'),quote:'> echo red',list:'- echo red',heading:'# echo red',
    accent:'écho echo red',astral:'𐐀 echo red',double:'echo '+code('red')+' **red**'};
  for(const [sample,text] of Object.entries(examples)){
    for(const [suffix,tail] of Object.entries(suffixes)){
      for(const mode of ['ltr','rtl','vertical']){
        for(const next of [false,true]){
          const config={bodyText:{...body,textAlign:'left'},direction:mode==='rtl'?'rtl':'ltr'};
          if(mode==='vertical')config.layout={layoutType:'single',writingMode:'vertical-rl'};
          const measure=suffix==='ideo'&&!next&&['plain','code','link'].includes(sample);
          const key=[sample,suffix,mode,next?'next':'end'].join('-');
          add(key,text+tail+(next?'\n\nNext paragraph.':''),{measure,config});
        }
      }
    }
  }
}

export function project(p,doc,source){
  const words=[],ranges=[],stops=[],hits=[],highlights=[];
  for(const block of doc.blocks)for(const l of block.lines){
    words.push([block.pageIndex,l.text]);ranges.push([l.sourceStart,l.sourceEnd]);
  }
  const first=source.split('\n')[0],end=first.length;
  const word=first.lastIndexOf('red')+3,marks=first.replace(/[ \t　\u2003\u00a0]+$/u,'').length;
  for(const at of [word,marks,end]){
    const c=p.caretRect(doc,at,{affinity:'upstream'});
    if(!c){stops.push(null);hits.push(null);continue;}
    const x=(c.from.x+c.to.x)/2,y=(c.from.y+c.to.y)/2;
    stops.push([c.pageIndex,x,y]);
    hits.push(p.caretAt(doc,c.pageIndex,x,y)?.offset??null);
  }
  for(const [start,until] of [[word-1,word],[marks,end]]){
    const rects=start===until?[]:p.rangeRects(doc,{start,end:until});
    highlights.push(rects.map(({pageIndex,rect:r})=>[pageIndex,r.x,r.y,r.width,r.height]));
  }
  return {words,ranges,stops,hits,highlights};
}

// Track a legal last line separately from an empty line introduced by
// the paragraph-ending glue. Use the same positions as trimmed-ends.
export function terminal(add, body, pt) {
  const sources = {
    plain: 'echo red', strong: 'echo **red**', lead: '**echo** red',
    link: '[echo](https://example.org) red', trailing: 'echo red　',
    words: 'echo ink red', hard: 'echo red  \nink', separate: 'echo red\n\nink',
    short: 'echo red\n\nink', foot: 'echo red\n\nink',
  };
  const margins = { top: pt(18), right: pt(18), bottom: pt(18), left: pt(18) };
  for (const [sample, source] of Object.entries(sources)) {
    for (const width of [23, 26, 32, 36, 39, 45, 59]) {
      for (const option of ['left', 'center', 'right', 'justify', 'greedy', 'unpenalized']) {
        const height = sample === 'short' ? 68 : sample === 'foot' ? 84 : 364;
        const textAlign = ['greedy', 'unpenalized'].includes(option) ? 'right' : option;
        const config = {
          page: { height: pt(height), width: pt(width + 36), margins, dpi: 72 },
          bodyText: { ...body, textAlign, optimalLineBreaking: option !== 'greedy',
            runtPenalty: option === 'unpenalized' ? 0 : 1000, runtMinCharacters: 20 },
        };
        const measure = width === 26 && option === 'right';
        add([sample, width, option].join('-'), source, { width, config, measure });
      }
    }
  }
}

// The final visible gap can share the leading caret of an opposite-
// direction word. Keep the two affinities and probe both sides.
export function suffix(p,doc,source){
  const first=source.split('\n')[0],at=first.length-1;
  const stops=[],hits=[];
  for(const affinity of ['upstream','downstream']){
    const c=p.caretRect(doc,at,{affinity});
    const {x:a,y:b}=c.from,{x:d,y:e}=c.to;
    const x=(a+d)/2,y=(b+e)/2;
    const vertical=Math.abs(d-a)>Math.abs(e-b);
    stops.push([c.pageIndex,x,y]);
    hits.push([-1e-5,0,1e-5].map(t=>p.caretAt(doc,c.pageIndex,x+(vertical?0:t),y+(vertical?t:0))?.offset??null));
  }
  return {stops,hits};
}
