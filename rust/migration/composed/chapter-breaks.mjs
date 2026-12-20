// An occupied recto or verso, a fresh sheet and a document start are
// different boundaries. Cross them with both sources of a break.
export function chapterBreaks(base) {
  const rows=[];
  const one='# Alpha {#a}\n\nText.';
  const two=one+'\n\n:::pagebreak\n\nMore.';
  const page=':::pagebreak';
  const next='# Beta {#b startAt=۳}\n\nLast.';
  const levels=base.headings.levels;
  const footer={elements:[{...base.footer.elements[0],content:'{pageNumber}/{totalPages} {chapterNumber} {chapterTitle}'}]};
  const add=(key,parts,bb,extra={},measure=false)=>{
    const level={...levels[0],breakBefore:bb};
    const config={...base,headings:{levels:[level]},footer,...extra};
    delete config.resourceTypes;
    rows.push({key,markdown:parts.filter(Boolean).join('\n\n'),config,resources:[],measure,breaks:true});
  };
  for (const parity of ['any','odd','even','always-odd','always-even']){
    const bb={enabled:true,parity};
    const command=':::pagebreak{parity='+parity+'}';
    const starts={start:'',odd:one,even:two,fresh:one+'\n\n'+page,front:'Prologue.'};
    for (const [at,prev] of Object.entries(starts)){
      add('heading-'+at+'-'+parity,[prev,next],bb,{},at==='even' && ['odd','always-odd'].includes(parity));
      add('command-'+at+'-'+parity,[prev,command,'Body.'],bb,{},at==='odd' && parity==='always-even');
    }
    add('default-'+parity,[one,command,'# Beta'],undefined);
    add('combined-'+parity,[two,command,next],bb);
    add('tail-'+parity,[two,command],bb);
    add('two-column-'+parity,[two,next],bb,{layout:{layoutType:'double'}},parity==='always-even');
    add('column-'+parity,[one,':::columnbreak','More.',next],bb,{layout:{layoutType:'double'}});
    add('disabled-'+parity,[one,next],{enabled:false,parity});
    add('restart-'+parity,[one,':::numbering{startAt=20}',next],bb);
    add('reference-'+parity,[one,'See :ref{id="b" style=pageNumber}.',next],bb,{},parity==='always-even');
    add('second-'+parity,[one,'## Beta','More.'],bb,{headings:{levels:[levels[0],{level:2,breakBefore:bb}]}});
    add('named-'+parity,[two,'# Beta {style=opener}'],{enabled:false},
      {headingStyles:[{id:'opener',level:1,name:'Opener',breakBefore:bb}]});
  }
  for(const [key,policy] of Object.entries({default:undefined,implicit:{enabled:true},none:{enabled:false}})){
    add('inherit-'+key,[two,next],policy);
  }
  add('book',Array.from({length:100},(_,i)=>'# Heading '+(i+1)+'\n\nText.'+(i%2===0?'\n\n'+page+'\n\nMore.':'')),
    {enabled:true,parity:'always-odd'},{locale:'en'},true);
  return rows;
}
