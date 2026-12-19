// Input and output of the public, already composed footnote API.
const single={layout:{layoutType:'single'}};
const paragraph='The light it gave was small, but it was enough to find the step. ';
const two='One note.[^a] Then another[^b].\n\n[^a]: A note with *italics*.\n\n[^b]: Another small note.';
const section='One[^a].\n\n:::pagebreak\n\nTwo[^b].\n\n[^a]: One note.\n\n[^b]: Two notes.';
const compact={page:{height:{value:8,unit:'cm'},width:{value:10,unit:'cm'}},...single};
const notes=(options={},config=single)=>({...config,footnotes:options});
export const cases=[
  ['note-one','A sentence.[^a]\n\n[^a]: A short note.',single],
  ['note-two',two,single],
  ['note-double',two,{}],
  ['note-repeated','First[^a], twice[^a].\n\n[^a]: Once.',single],
  ['note-page-break',section,single],
  ['note-no-rule',two,notes({separator:{enabled:false}})],
  ['note-inline',two,notes({markerPosition:'inline'})],
  ['note-number-inline',two,notes({noteNumberPosition:'inline'})],
  ['note-gap',two,notes({numberGap:'em',spaceAbove:{value:1,unit:'em'},spaceBelowRule:{value:2,unit:'pt'}})],
  ['note-style',two,notes({fontSize:{value:6,unit:'pt'},lineHeight:{value:1.6,unit:'em'},firstLineIndent:{value:1,unit:'em'},separator:{width:.6,lineWidth:{value:1,unit:'pt'},color:{hex:'#cc0000'}}})],
  ['note-template',two,notes({markerTemplate:'({n})'})],
  ['note-roman',two,notes({numberFormat:'lower-roman'})],
  ['note-symbols',two,notes({numberFormat:'symbols'})],
  ['note-custom-symbols',two,notes({numberFormat:'symbols',symbols:['*']})],
  ['note-renumber',section,notes({numbering:'page'})],
  ['note-long','A sentence.[^a]\n\n[^a]: '+paragraph.repeat(8).trim(),single],
  ['note-flow',paragraph.repeat(5)+'See here.[^a] '+paragraph.repeat(5)+'\n\n[^a]: The note.',compact],
  ['note-carry',paragraph.repeat(4)+'Here[^a].\n\nNext paragraph.\n\n[^a]: '+paragraph.repeat(2).trim(),compact],
  ['note-column-mark','Before.[^a]\n\n:::columnbreak\n\nAfter.[^b]\n\n[^a]: A note.\n\n[^b]: A second note.',notes({numbering:'column'},{})],
  ['note-end',two,notes({placement:'chapterEnd'})],
  ['note-end-text',two,notes({placement:'chapterEnd',chapterEndAlign:'text'})],
  ['note-spread',section,notes({placement:'spread'})],
  ['sup-sub','E = mc^2^ and H~2~O.',single],
  ['stacked','A term T~0~^2^ and one T^2^~0~.',single],
];
const px=x=>Math.round(x*100);
const box=b=>[px(b.x),px(b.y),px(b.width),px(b.height)];
export function project(doc){
  const areas=[], columns=[], lines=[], blocks=[];
  for(const p of doc.pages){
    for(const c of p.columns)columns.push([p.index,c.index,...box(c.bbox),px(c.bbox.height-c.availableHeight)]);
    for(const a of p.footnoteAreas??[]){
      const r=a.rule;
      areas.push([p.index,a.columnIndex,a.noteIds,...box(a.bbox),r?[px(r.x),px(r.y),px(r.width),px(r.lineWidthPx),r.color.toLowerCase()]:null]);
    }
  }
  for(const b of doc.blocks){
    const pre=[b.pageIndex,b.columnIndex,b.footnoteNote??''];
    blocks.push([...pre,...box(b.bbox)]);
    for(const l of b.lines)lines.push([...pre,l.text,l.sourceStart,l.sourceEnd,...box(l.bbox),px(l.baseline),!!l.hyphenated]);
  }
  // Body and out-of-flow notes use separate arrays in some consumers.
  // Sort by page, frame, box top and left for a physical comparison.
  const order=(x,y)=>x[0]-y[0]||x[1]-y[1]||x.at(-3)-y.at(-3)||x.at(-4)-y.at(-4);
  blocks.sort(order);
  lines.sort((x,y)=>x[0]-y[0]||x[1]-y[1]||x[7]-y[7]||x[6]-y[6]);
  return {areas,columns,lines,blocks};
}
