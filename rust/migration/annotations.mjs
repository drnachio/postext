// Freeze what 1.x answers for notes that a host keeps on a text: the pieces
// of each marked range, its marks, the caret of an insertion, the interval
// of the index marks of the source, and the anchors that edits carry along.
// The cases are those of packages/postext/src/__tests__/annotate, with the
// faces of the command-line package in place of a stub, and others with a
// mark across two pages, a chip, an Arabic word and vertical text.
//   POSTEXT_NAMED_FONTS=DIR POSTEXT_LETTER_DIST=DIST POSTEXT_ENGINE=wasm \
//     node annotations.mjs OUT
// Rust reads the file in crates/engine/tests/annotation_ranges.rs.
import {strict as assert} from 'node:assert';
import {readFileSync,writeFileSync} from 'node:fs';

process.env.POSTEXT_FACES='cli';
const {p,load,missing}=await import('./openers/faces.mjs');
const shaping=await load('shaping/index');
const {layoutAnnotations,textAnchor,resolveAnchor,applyEdits,mapOffset}=await load('annotate/index');
const {rangeRects,caretRect}=await load('geometry/index');
const {extractIndexMarks}=await load('parse/index');
for(const [family,file] of [['Amiri','arabic/amiri-subset.ttf'],['Noto','cjk/noto-serif-jp-vertical.ttf']]){
  const bytes=readFileSync(new URL('../../packages/postext-pdf/src/__tests__/fixtures/'+file,import.meta.url));
  assert(shaping.noteMeasuredFace(family,400,'normal',bytes),file);
}
const pt=value=>({value,unit:'pt'});
const round=v=>Math.round(v*1e4)/1e4;
const rect=r=>[r.x,r.y,r.width,r.height].map(round);
const page=(width,height,side)=>({width:pt(width),height:pt(height),margins:{top:pt(40),bottom:pt(40),left:pt(side),right:pt(side)}});
const body=(fontFamily='EB Garamond')=>({fontFamily,fontSize:pt(10),lineHeight:pt(16),textAlign:'justify'});
const find=(text,word,nth=0)=>{
  let i=-1;
  for(let k=0;k<=nth;k++){i=text.indexOf(word,i+1);assert(i>=0,word)}
  return [i,i+word.length];
};

// Text of marks.test.ts.
const PARA='The keeper walked the hives at dawn, lifting each lid with care and reading the frames for brood, honey and the queen. A hive that hums low in the cold keeps its cluster tight; one that roars at noon wants more room before the flow.';
const APIARY=['# The apiary','',PARA,'',PARA,''].join('\n');
const flat={headings:{balancing:{enabled:false}}};
const apiary={locale:'en',page:page(300,420,50),bodyText:body(),...flat};
// Text of anchors.test.ts.
const WINTER='---\ntitle: Winter\n---\n\n# Winter\n\nThe hive is severe in the cold. A severe winter thins the cluster.\n\nIn spring the keeper opens the hive.\n';
const KANA='ひらかなをたてにくみます。カタカナもおなしです。本を書く人は、明るいところで見直します。';
const ARABIC='يكتب المحرر العنوان في الكتاب، :index[ثم يكتب المحرر الكلام]{term="كلام"} في السطر.'.replaceAll('ف','ب').replaceAll('ث','ت').replaceAll('ط','ت');
const LONG='ordinary words of a sentence that keeps going until the page ends and the next one takes the rest of it';
const documents=[
  {key:'marks',markdown:APIARY,config:apiary,words:['hives at dawn','lifting','honey','brood','hives','at','dawn','queen',['keeper',1],PARA.slice(0,40),PARA,APIARY.slice(APIARY.indexOf(PARA))]},
  {key:'two pages',markdown:`Before it. ${LONG}.\n\nA :index[mark with ${LONG}, ${LONG}]{term="mark"} ends here.\n\nAfter it. ${LONG}.`,
    config:{locale:'en',page:page(180,150,30),layout:{layoutType:'single'},bodyText:body()},words:['mark with','the page ends','A','After it']},
  {key:'two columns',markdown:Array.from({length:9},(_,i)=>`Row ${i}. The ${LONG}.`).join('\n\n'),
    config:{locale:'en',page:page(320,240,30),layout:{layoutType:'double'},bodyText:body()},words:['Row 1',['ordinary words',2],Array.from({length:9},(_,i)=>`Row ${i}. The ${LONG}.`).join('\n\n')]},
  {key:'chip',markdown:'Press :chip[Ctrl]{style=key} and :chip[a wide key]{style=key}, then :chip[File]{style=key} and :index[open]{term="file"} it again.',
    config:{locale:'en',page:page(300,300,50),layout:{layoutType:'single'},bodyText:{...body(),textAlign:'left'},chipStyles:[{id:'key',backgroundEnabled:false}]},
    words:['Press','and',':chip[Ctrl]{style=key}','Press :chip[Ctrl]{style=key} and','again']},
  {key:'arabic',markdown:ARABIC+'\n\n'+ARABIC,config:{locale:'ar',page:page(260,300,50),layout:{layoutType:'single'},bodyText:body('Amiri')},
    words:['المحرر','الكتاب','يكتب المحرر']},
  {key:'vertical',markdown:KANA+'\n\n'+KANA,config:{locale:'ja',page:page(300,420,40),bodyText:body('Noto'),...flat,layout:{writingMode:'vertical-rl'}},
    words:['をたてにくみ','カタカナ','本',KANA]},
  {key:'winter',markdown:WINTER,config:{locale:'en',page:page(300,420,50),layout:{layoutType:'single'},bodyText:body()},words:['severe',['severe',1],'cluster','keeper']},
];
const geometry=(doc,[start,end])=>{
  const range={start,end};
  const pieces=rangeRects(doc,range);
  // Each kind of mark has a stroke for each piece. The engine draws none.
  const shapes=layoutAnnotations(doc,['highlight','underline','strike','box'].map(kind=>({id:kind,kind,range})));
  for(const kind of ['highlight','underline','strike','box']){
    const own=shapes.filter(s=>s.kind===kind);
    assert.deepEqual(own.map(s=>s.pageIndex),[...new Set(pieces.map(q=>q.pageIndex))]);
    assert.equal(own.flatMap(s=>s.primitives).length,pieces.length);
  }
  const caret=caretRect(doc,start,{affinity:'downstream'});
  return {range:[start,end],pieces:pieces.map(q=>[q.pageIndex,...rect(q.rect)]),
    caret:caret&&[caret.pageIndex,...[caret.from.x,caret.from.y,caret.to.x,caret.to.y].map(round)]};
};
const build=(markdown,config)=>p.buildDocument({markdown},config);
const cases=documents.map(({key,markdown,config,words})=>{
  missing.clear();
  const doc=build(markdown,config);
  assert.deepEqual([...missing],[],key);
  const marks=(extractIndexMarks(markdown)?.marks??[]).map(({mark})=>[mark.sourceStart,mark.sourceEnd]);
  const ranges=[...words.map(w=>Array.isArray(w)?find(markdown,...w):find(markdown,w)),...marks];
  return {key,markdown,config,pages:doc.pages.length,marks,ranges:ranges.map(r=>geometry(doc,r))};
});

// Edits that carry the anchors, and where 1.x finds them again.
const at=(text,word,nth)=>{const [start,end]=find(text,word,nth);return {start,end}};
const kept=(text,ranges)=>ranges.map(r=>textAnchor(text,r));
const carried=[];
const carry=(key,text,edits,anchors,config)=>{
  const result=applyEdits(text,edits,anchors);
  const found=result.anchors.map(({anchor,touched})=>{
    const seen=resolveAnchor(result.markdown,anchor);
    return {range:[anchor.start,anchor.end],text:result.markdown.slice(anchor.start,anchor.end),touched,status:seen.status};
  });
  // The anchor as it was written, looked for in the new text on its words
  // alone. It must be where the edits carried it.
  const again=anchors.map(a=>{const seen=resolveAnchor(result.markdown,a);return seen.status==='orphaned'?null:[seen.start,seen.end]});
  const row={key,text,edits:edits.map(e=>[e.start,e.end,e.text]),anchors:anchors.map(a=>[a.start,a.end]),markdown:result.markdown,found,again};
  if(config){
    const doc=build(result.markdown,config);
    row.config=config;
    row.pieces=found.map(f=>rangeRects(doc,{start:f.range[0],end:f.range[1]}).map(q=>[q.pageIndex,...rect(q.rect)]));
  }
  carried.push(row);
};
const winter=documents.at(-1).config;
const [severe,cluster,keeper]=kept(WINTER,[at(WINTER,'severe',1),at(WINTER,'cluster'),at(WINTER,'keeper')]);
const put=(at,text)=>({start:at,end:at,text});
carry('any order',WINTER,[{...at(WINTER,'keeper'),text:'beekeeper'},{...at(WINTER,'severe'),text:'harsh'},put(at(WINTER,'winter').start,'long ')],[severe,cluster,keeper],winter);
carry('at its ends',WINTER,[put(cluster.start,'bee '),put(cluster.end,"'s core")],[cluster],winter);
carry('text before it',WINTER,[{...at(WINTER,'# Winter'),text:'# The long winter'}],kept(WINTER,[at(WINTER,'severe')]),winter);
carry('taken away',WINTER,[{...at(WINTER,'The hive is severe in the cold. '),text:''}],kept(WINTER,[at(WINTER,'is severe in the cold')]),winter);
carry('a point',WINTER,[{...at(WINTER,'# Winter'),text:'# Winter, again'}],kept(WINTER,[{start:at(WINTER,'cluster').start,end:at(WINTER,'cluster').start}]),winter);
const zh='此開卷第一回也。作者自云：因曾歷過一番夢幻之後，故將真事隱去。';
carry('chinese',zh,[put(0,'前言。')],kept(zh,[at(zh,'夢幻')]));
const ar='قال الراوي: كان النحّال يفتح الخلية في الصباح الباكر.';
carry('arabic',ar,[put(0,'مقدمة. ')],kept(ar,[at(ar,'الخلية')]));
const bees='Bees 🐝 and more bees 🐝 here.';
carry('astral',bees,[put(0,'Intro. 🐝 ')],kept(bees,[at(bees,'🐝',1),at(bees,'more')]));
// The random rounds of anchors.test.ts, with the same generator.
let seed=7;
const rand=n=>{seed=(seed*1103515245+12345)%2147483648;return seed%n};
const words=WINTER.split(/(?<=\s)/);
for(let round=0;round<200;round++){
  const anchors=[],taken=[];
  let pos=0;
  for(const w of words){
    const word=w.trim();
    if(word.length>3&&rand(5)===0&&anchors.length<3){
      anchors.push(textAnchor(WINTER,{start:pos,end:pos+word.length}));
      taken.push([pos,pos+word.length]);
    }
    pos+=w.length;
  }
  const edits=[];
  let last=0;
  for(let k=0;k<4;k++){
    const start=last+rand(Math.max(1,Math.floor((WINTER.length-last)/3)));
    const end=Math.min(WINTER.length,start+rand(6));
    if(taken.some(([a,b])=>start<b&&end>a)||taken.some(([a,b])=>start===end&&start>a&&start<b))continue;
    edits.push({start,end,text:['','new ','x','á'][rand(4)]});
    last=end+1;
    if(last>=WINTER.length)break;
  }
  carry('round '+round,WINTER,edits,anchors);
}
// Where a position goes on each side of an edit.
const offsets=[
  ['abcdef',[[2,2,'XY'],[3,5,'Z']],[1,2,4,5,6]],
  ['ab',[[1,1,'X'],[1,1,'Y']],[0,1,2]],
].map(([text,edits,places])=>{
  const {map,markdown}=applyEdits(text,edits.map(([start,end,t])=>({start,end,text:t})));
  return {text,edits,markdown,places:places.map(n=>[n,mapOffset(map,n,'before'),mapOffset(map,n,'after')])};
});
const lines=rows=>rows.map(r=>JSON.stringify(r)).join(',\n');
writeFileSync(process.argv[2],`{"cases":[\n${lines(cases)}\n],"carried":[\n${lines(carried)}\n],"offsets":[\n${lines(offsets)}\n]}\n`);
console.log(cases.map(c=>`${c.key} ${c.pages} pages, ${c.ranges.length} ranges`).join('\n'),'\n'+carried.length,'edited texts');
