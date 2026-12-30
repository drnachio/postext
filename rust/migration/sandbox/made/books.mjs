// Small books for what a chapter inherits and no public book shows. Each is
// a bundle: a manifest and its files, set with the fonts of postext-cli.
const mm=value=>({value,unit:'mm'}),pt=value=>({value,unit:'pt'});
const WORDS=`the a of and in to with from under over between lantern harbour keeper window morning evening river mountain council library
 printer paper margin letter measure column chapter observation instrument temperature distance movement particular considerable
 necessary different ancient quiet narrow bright heavy slow northern wooden careful ordinary carried opened measured described
 remembered followed returned printed gathered answered crossed waited turned stood found kept left held brought although because
 while before after until where which nobody everyone sometimes usually nevertheless afterwards together`.split(/\s+/);
/** `count` sentences, the same ones for the same `seed`. */
function prose(count,seed){
  let state=seed*7919+17;const next=n=>{state=(state*1103515245+12345)%2147483648;return Math.floor(state/65536)%n;};
  return Array.from({length:count},()=>{const text=Array.from({length:6+next(14)},(_,i)=>WORDS[next(WORDS.length)]+(i%7===5&&next(3)===0?',':'')).join(' ').replace(/,$/,'');
    return text[0].toUpperCase()+text.slice(1)+'.';}).join(' ');
}
const paragraphs=(count,seed)=>Array.from({length:count},(_,i)=>prose(4+(seed+i)%4,seed*31+i)).join('\n\n');
const chapter=(title,seed,...parts)=>[`# ${title}`,paragraphs(3,seed),...parts,paragraphs(2,seed+50)].join('\n\n')+'\n';

const face=(name,file,...looks)=>({id:name.replace(' ',''),name,variants:looks.map(([weight,style,mark])=>({weight,style,file:`fonts/${file}-${mark}.ttf`,format:'ttf'}))});
const FONTS=[
  face('EB Garamond','EBGaramond',[400,'normal','400'],[400,'italic','400i'],[700,'normal','700'],[700,'italic','700i']),
  face('Open Sans','OpenSans',[400,'normal','400'],[400,'italic','400i'],[600,'normal','600'],[700,'normal','700'],[700,'italic','700i']),
];
const PAGE={width:mm(150),height:mm(200),margins:{top:mm(18),bottom:mm(20),left:mm(18),right:mm(16)}};
const SHAPES={
  wide:'<svg xmlns="http://www.w3.org/2000/svg" width="300" height="120" viewBox="0 0 300 120"><rect x="5" y="5" width="290" height="110" fill="#dfe7ee" stroke="#23405a"/></svg>',
  tall:'<svg xmlns="http://www.w3.org/2000/svg" width="160" height="200" viewBox="0 0 160 200"><circle cx="80" cy="100" r="70" fill="#eee0cc" stroke="#5a4023"/></svg>',
};
const figure=(id,shape,caption)=>({id,typeId:'figure',kind:'svg',file:`resources/${shape}.svg`,caption});
const running=content=>({elements:[{kind:'text',id:'folio',content,fontSize:pt(8),placement:{anchor:{to:'container',edge:'bottom'},size:{width:'auto',height:'auto'}}}]});
function bundle(id,{config={},resources=[],start,cover},...texts){
  const files=Object.fromEntries(texts.map((text,i)=>[`chapters/${i+1}.md`,Buffer.from(text)]));
  for(const [name,svg] of Object.entries(SHAPES))files[`resources/${name}.svg`]=Buffer.from(svg);
  if(cover)files['cover.md']=Buffer.from(cover);
  return {files,manifest:{id:`made-${id}`,name:id,version:2,configVersion:29,locale:'en',chapters:texts.map((_,i)=>({title:`Chapter ${i+1}`,file:`chapters/${i+1}.md`})),
    config:{bodyText:{fontFamily:'EB Garamond'},...config,page:{...PAGE,...config.page}},resources,fonts:FONTS,...(start?{start}:{}),...(cover?{coverMarkdown:'cover.md'}:{})}};
}

const WORKS=`---
references:
  - id: smith
    type: book
    title: The Bees of the Harbour
    publisher: North Press
    author: [{family: Smith, given: Ann}]
    issued: {date-parts: [[2001]]}
  - id: jones
    type: book
    title: The Hive
    publisher: South Press
    author: [{family: Jones, given: Bob}]
    issued: {date-parts: [[2005]]}
  - id: abel
    type: article-journal
    title: Lanterns and moths
    container-title: Journal of Light
    volume: 4
    page: 11-19
    author: [{family: Abel, given: Eva}, {family: Smith, given: Ann}]
    issued: {date-parts: [[2010]]}
---

`;
const citing=(id,citations,more={})=>()=>bundle(id,{config:{citations,footnotes:{numbering:'document'},...more}},
  WORKS+chapter('Bees',1,'A first claim [@smith]. Another one[^a] rests on two works [@jones; @smith, p. 12].','[^a]: A note of the first chapter.'),
  chapter('Hives',2,'As @abel shows, the hive[^b] comes later [@jones, pp. 3-5].','[^b]: A note of the second chapter, which cites [@abel].'),
  chapter('Lamps',3,'The last word[^c] is of an old friend [@smith]. And again [@smith, p. 40].','[^c]: A note of the third chapter.'),
  '# Works\n\n:::bibliography\n');

const TERMS=`:::terms
pdfua:
  short: PDF/UA
  long: PDF for Universal Accessibility
  description: The standard for files that everyone can read.
kerning:
  term: kerning
  description: The space between a pair of letters, adjusted for that pair.
  seeAlso: tracking
tracking:
  term: tracking
  description: Letter-spacing applied to a whole run of text.
:::`;
const glossary=(id,config)=>()=>bundle(id,{config:{glossary:config,footnotes:{numbering:'document'},...(config.margin?{page:{margins:{top:mm(18),bottom:mm(20),left:mm(18),right:mm(45)}}}:{})}},
  chapter('Files',4,TERMS,'A file that meets :gls{pdfua} is tagged. Every :gls{pdfua} validator reads it.'),
  chapter('Letters',5,'Here :gls{pdfua} comes back, and :gls{kerning} is new. A note stands here too.[^n]','[^n]: With its own :gls{tracking}.'),
  chapter('Spaces',6,'Both :glspl{kerning} and :gls{tracking} were read before.'),
  '# Terms\n\n:::glossary\n');

const conditions=(id,active)=>()=>bundle(id,{config:{
  conditions:{axes:{audience:{values:['student','teacher']}},variants:{teacher:{audience:'teacher'}},...(active?{active}:{})},
  variables:{press:'North Press',tool:{$by:'audience',teacher:'the key',$default:'the book'}}}},
  chapter('Versions',7,':::when{output=pdf}\n'+prose(9,70)+'\n:::',':::when{output=html}\n'+prose(4,71)+'\n:::',':::when{output=epub}\n'+prose(12,72)+'\n:::','Read :var{tool} of :var{press}.'),
  chapter('Audience',8,':::when{audience=teacher}\n**Teaching tip.** '+prose(14,80)+'\n:::\n:::otherwise\n'+prose(2,81)+'\n:::','The page has a note.[^v]','[^v]: For everyone.'),
  chapter('After',9));

const EXERCISES={exercises:{solutions:{placement:'chapterEnd'}}};
const asks=n=>`:::exercise{#ex-${n}}
Choose the right answer.

- [ ] Venus
- [x] Mercury
- [ ] Mars

:::solution
Mercury is the nearest. ${prose(2,n)}
:::
:::

:::exercise
Complete the text.

The lamp was lit by the [[keeper]] before the [[storm]].
:::`;

const INKS={colorPalette:[
  {id:'accent',name:'Accent',value:{hex:'#1f3f99',model:'spot',overprint:true,spot:{name:'PANTONE 286 C',cmyk:{c:100,m:66,y:0,k:2}}}},
  {id:'ink',name:'Ink',value:{hex:'#111111',model:'hex'}}]};
const accent={hex:'#1f3f99',model:'spot',overprint:true,paletteId:'accent',spot:{name:'PANTONE 286 C',cmyk:{c:100,m:66,y:0,k:2}}};

const frame=(name,width,height,more)=>({name,width:mm(width),height:typeof height==='number'?mm(height):height,placement:{anchor:{to:'container',edge:'top-left'}},...more});
const SENDS={pageTemplates:[
  {id:'story',header:false,frames:[frame('text',110,60,{flow:true,overflow:{continueIn:'page:{attr.goes}',mark:'Goes on at page {page}',fromMark:'From page {page}'},fit:{shrinkText:false}})]},
  {id:'landing',header:false,frames:[frame('short',110,40,{flow:true}),{name:'rest',width:mm(110),height:mm(110),placement:{anchor:{to:'#short',edge:'below'},offset:{y:mm(6)}}}]},
  {id:'plain',header:false,frames:[frame('text',110,150,{flow:true})]}]};
const page=(attributes,seed,count)=>`::::page{${attributes}}\n${prose(count,seed)}\n::::\n`;

const TUNE='```abc\nX:1\nT:The Harbour\nM:3/4\nL:1/8\nK:G\n'+'D2|G4 B2|A3 G A2|B2 G4|G4 D2|G4 B2|A3 B c2|d6|d4 e2|\n'.repeat(3)+'```';

export const made={
  // Citations of the whole book: numbers, names, notes and by chapter.
  'cite-numbers':citing('cite-numbers',{style:'ieee'}),
  'cite-names':citing('cite-names',{style:'apa'}),
  'cite-notes':citing('cite-notes',{style:'chicago-notes-bibliography'}),
  'cite-chapter':citing('cite-chapter',{style:'ieee',numbering:'chapter',bibliography:{scope:'chapter'}}),
  // The first use of a term is of the book, and its note stands in the margin.
  glossary:glossary('glossary',{firstUse:{scope:'book'}}),
  'glossary-margin':glossary('glossary-margin',{margin:{enabled:true,use:'first',side:'right',maxLines:8,fallback:'footnote'}}),
  // Notes counted through the book, without a citation.
  notes:()=>bundle('notes',{config:{footnotes:{numbering:'document'}}},
    ...[1,2,3].map(i=>chapter(`Notes ${i}`,10+i,`One[^a] and two.[^b]`,`[^a]: The first note of chapter ${i}.`,`[^b]: ${prose(2,i)}`))),
  // Lines counted through the book, with a count that starts again.
  lines:()=>bundle('lines',{config:{lineNumbers:{enabled:true,count:'all',restart:'document',interval:5}}},
    chapter('First',14),chapter('Second',15,':::numbering{lines=1}',paragraphs(3,16)),chapter('Third',17)),
  // Running heads: a chapter without a title, guide words, the count of pages of the book.
  heads:()=>bundle('heads',{config:{header:running('{chapterTitle} / {sectionTitle} / {firstMark.h2} - {lastMark.h2}'),footer:running('{pageNumber} of {bookTotalPages}'),
    headings:{levels:[{level:1,breakBefore:{enabled:true,parity:'odd'}}]}}},
    chapter('One',20,'## The lamp',paragraphs(4,21),'## The wick',paragraphs(3,22)),paragraphs(9,23)+'\n',chapter('Three',24),'## Only a section\n\n'+paragraphs(8,25)+'\n'),
  // A story that goes on in a page of a later chapter.
  jump:()=>bundle('jump',{config:SENDS},'::::page{template="story" goes="landing"}\n'+prose(20,30)+'\n\n## The rest {#rest}\n\n'+prose(16,39)+':index{term="Lamp"} See :ref{id="rest"}.\n::::\n',chapter('Between',31),page('template="landing" id="landing"',32,4),chapter('End',33,'As in :ref{id="rest" style=page}.'),'# Index\n\n:::index\n'),
  // Composed pages that send nothing, in a book whose templates could.
  'page-ids':()=>bundle('page-ids',{config:SENDS},page('template="plain"',34,6),page('template="plain" id="second"',35,7)+'\n'+page('template="plain"',36,5),page('template="plain" id="third"',37,8),chapter('End',38)),
  // Styles of a chapter and of a part, also for the chapters after it.
  'chapter-styles':()=>bundle('chapter-styles',{config:{header:running('{chapterTitle}'),chapterStyles:[
    {id:'notes',name:'Notes',config:{layout:{layoutType:'double'},bodyText:{fontSize:pt(7)},header:{elements:[]}}},
    {id:'appendix',name:'Appendix',config:{page:{margins:{left:mm(30)}},bodyText:{fontFamily:'Open Sans'}}}]}},
    chapter('Plain',40),'---\nchapterStyle: notes\n---\n'+chapter('Small',41),chapter('Plain again',42),
    ':::part{number="II" title="Appendices" style="appendix"}\n:::\n\n'+chapter('Appendix A',43),chapter('Appendix B',44)),
  // A part that colours the chapters after it, over a spot ink, and one that opens at the end of a chapter.
  part:()=>bundle('part',{resources:[figure('fig-a','wide','The lamp')],config:{...INKS,headings:{color:accent},header:running('{partNumber} {partTitle}')}},
    chapter('Before',45),':::part{number="I" title="First part" palette="accent=#8f6408"}\n:::\n\n'+chapter('Opened',46,'- one\n- two'),chapter('Inside',47,'**Bold words** and :ref{id="fig-a"}.','::resource{id="fig-a"}')+'\n:::part{number="II" title="Second part"}\n:::\n',
    chapter('Next',48)),
  // Contents, lists, index and references to other chapters.
  outline:()=>bundle('outline',{config:{footnotes:{numbering:'document'}},resources:[figure('fig-a','wide','The lamp of the harbour'),figure('fig-b','tall','The wick'),figure('fig-c','wide','The river')]},
    '# Contents\n\n:::toc\n\n:::toc{of="figure"}\n',
    '# Lamps {#lamps}\n\n'+paragraphs(2,60)+'\n\nSee :ref{id="fig-c"} in :ref{id="rivers"}, on :ref{id="rivers" style=page}.:index{term="Lamp!harbour"}\n\n::resource{id="fig-a"}\n\n$$E=mc^2 \\label{eq-one}$$\n\n'+paragraphs(3,61)+'\n',
    '# Wicks {#wicks}\n\n'+paragraphs(3,62)+'\n\nThe :index[wick] is short: see :ref{id="lamps"}, :ref{id="fig-a"} and \\eqref{eq-one}.\n\n::resource{id="fig-b"}\n\n$$a=b \\label{eq-two}$$\n\n'+paragraphs(2,63)+'\n',
    '# Rivers {#rivers}\n\n'+paragraphs(3,64)+'\n\nThe :index[lamp] again, as in :ref{id="eq-two"}.:index{term="Lamp!harbour"}\n\n::resource{id="fig-c"}\n\n'+paragraphs(2,65)+'\n',
    '# Index\n\n:::index\n'),
  // One chapter with its own contents: the outline of the book is its own.
  single:()=>bundle('single',{},'# Alone\n\n:::toc\n\n'+['Lamp','Wick','River'].map((t,i)=>`## ${t} {#s${i}}\n\n${paragraphs(4,66+i)}\n\nSee :ref{id="s${(i+1)%3}"}.`).join('\n\n')+'\n'),
  // Solutions at the end of each chapter, and those of the book in the last one.
  exercises:()=>bundle('exercises',{config:EXERCISES},chapter('Planets',70,asks(1)),chapter('Storms',71,asks(2)),'# Answers\n\n:::solutions{scope="book"}\n'),
  scores:()=>bundle('scores',{},chapter('Songs',72,TUNE),chapter('More songs',73,TUNE,TUNE)),
  // One text for each output, and the version of the teacher.
  conditions:conditions('conditions'),
  'conditions-teacher':conditions('conditions-teacher','teacher'),
  // An article counts through the document. Its chapters inherit that.
  article:()=>bundle('article',{resources:[figure('fig-a','wide','The lamp'),figure('fig-b','tall','The wick')]},
    '---\narticle:\n  type: research-article\n  volume: 12\n  fpage: 181\n---\n\n'+chapter('Methods',74,'See :ref{id="fig-a"}.','::resource{id="fig-a"}','$$a=b \\label{eq-m}$$'),
    chapter('Results',75,'See :ref{id="fig-b"}.','::resource{id="fig-b"}','$$c=d \\label{eq-r}$$')),
  // A book that begins after another one, with a format and a number of page of its own.
  start:()=>bundle('start',{config:{footnotes:{numbering:'document'},footer:running('{pageNumber}')},start:{pageIndexOffset:57,pageNumbering:{format:'lower-roman',startAt:58},headings:{h1:4,h2:0,h3:0,h4:0,h5:0,h6:0},footnoteNumber:9}},
    chapter('Fifth',76,'A note.[^a]','[^a]: The tenth.'),':::numbering{format="decimal" startAt=1}\n\n'+chapter('Sixth',77,'A note.[^a]','[^a]: The eleventh.'),chapter('Seventh',78)),
  // A box taller than its page, a warning that only `warnings` has.
  overflow:()=>bundle('overflow',{config:{calloutStyles:[{id:'note',title:'Note',span:'column',keepTogether:true,splitMinLines:200}]}},
    chapter('Room',79),chapter('No room',80,`:::callout{type="note"}\n${prose(90,81)}\n:::`)),
  // The grid of characters, where 1.x says why the columns end short.
  grid:()=>bundle('grid',{config:{cjk:{grid:{enabled:true}}}},chapter('Squares',87),chapter('More squares',88)),
  // A family without a file: the canvas measures it, in 1.x only.
  'no-file':()=>bundle('no-file',{config:{headings:{fontFamily:'Arial'}}},chapter('Outside',82),chapter('Inside',83)),
  // Printed versions with a jacket and endpapers, and text for the cover.
  cover:()=>bundle('cover',{config:{production:{versions:[{id:'hardcover',name:'Hardcover',binding:'case-flat',caseMaterial:'cloth',flaps:true},{id:'paperback',name:'Paperback',binding:'perfect',spineText:{minSpine:1}}]}},
    cover:`:::frame{slot="back"}\n${prose(5,84)}\n:::\n`},'---\ntitle: The Lamps\nauthor: Ann Smith\n---\n\n'+chapter('One',85),chapter('Two',86)),
};
