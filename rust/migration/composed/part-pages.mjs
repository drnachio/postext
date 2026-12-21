// Original 1.x measurements of part boundaries, body text and opener ink.
// The same font files are registered by the native example. No system faces.
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
const root=new URL('../../../',import.meta.url);
const require=createRequire(new URL('packages/postext-cli/package.json',root));
const library=id=>import(pathToFileURL(require.resolve(id)).href);
const p=await library('postext'),fonts=await library('postext/shaping');
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
await fonts.measureWithFontFiles({});
for(const family of ['EB Garamond','Open Sans']){
  for(const [w,s] of [[400,''],[400,'i'],[700,''],[700,'i'],...(family==='Open Sans'?[[600,'']]:[])]){
    const file=family.replace(' ','')+'-'+w+s+'.ttf';
    fonts.noteMeasuredFace(family,w,s?'italic':'normal',readFileSync(new URL('packages/postext-cli/fonts/'+file,root)));
  }
}
const pt=value=>({value,unit:'pt'});
const margins=(top=18,right=18,bottom=18,left=18)=>({top:pt(top),right:pt(right),bottom:pt(bottom),left:pt(left)});
const page={width:pt(360),height:pt(246),dpi:72,margins:margins()};
const fontFamily='EB Garamond';
const plain={locale:'en',page,layout:{layoutType:'double'},
  bodyText:{fontFamily,fontSize:pt(12),lineHeight:pt(16),firstLineIndent:pt(0),textAlign:'left',hyphenation:{enabled:false}},
  parts:{margins:margins(60,24,12,30)},
  footer:{elements:[]},header:{elements:[]},
};
const part=(body='',extra='')=>':::part{number="III" title="Foundations"'+extra+'}\n'+(body?body+'\n':'')+':::';
const short=part('Three rivers meet.\n\n1. First chapter\n2. Last chapter');
const pages=(...items)=>items.filter(Boolean).join('\n\n');

const rows=[];
const after='After.';
const one='Before.';
const two=pages(one,':::pagebreak','More.');
const measure=new Set(['before-odd','styled','long','empty','hidden','design']);
function add(key,markdown,settings={},config={}){
  rows.push({key,markdown,config:{...plain,...config,parts:{...plain.parts,...settings}},measure:measure.has(key)});
}
const breaks=['any','odd','even','always-odd','always-even'];
for(const parity of breaks){
  const before={breakBefore:{parity}},next={breakAfter:{enabled:true,parity}};
  for(const [name,prior] of Object.entries({start:'',before:one,even:two,fresh:pages(one,':::pagebreak')})){
    add(name+'-'+parity,pages(prior,short,after),before);
  }
  add('after-'+parity,pages(short,after),next);
  add('heading-'+parity,pages(short,'# The shore',after),next,{
    headings:{levels:[{level:1,breakBefore:{enabled:true,parity:'even'}}]},
  });
  add('mirror-'+parity,pages(one,short,after),{...before,margins:{...plain.parts.margins,mirror:true}});
}
add('ordinary',pages(one,after));
add('empty',part());
add('empty-body',pages(one,part(),after));
add('body-at-end',pages(one,short));
add('consecutive',pages(part(),part().replace('III','IV'),after));
add('trailing',pages(part(),part().replace('III','IV')));
add('same-sheet',pages(one,short,after),{breakAfter:{enabled:false}});
add('same-sheet-empty',pages(one,part(),after),{breakAfter:{enabled:false}});
add('hidden',pages(one,short,after),{page:false});
for(const flag of ['0','no','off','false','true']){
  add('fence-'+flag,pages(one,part('The body.', ' page="'+flag+'"'),after));
}
add('nested',pages(one,'::::part{number="III" title="Islands"}',part('Nested.'),'More.','::::',after));
add('no-title',pages(':::part{number="4"}\n:::',after));
add('unnumbered',pages(':::part{title="Land"}\n:::',after));
add('sources',pages('Preface 🦉.',part('The body.').replace('Foundations','  River 🦉 flows  '),after));
const styled={bodyStyle:{fontFamily:'Open Sans',fontSize:pt(15),lineHeight:pt(19),
  textAlign:'center',color:{hex:'#883311',model:'hex'},numberColor:{hex:'#006677',model:'hex'}}};
add('styled',pages(one,short,after),styled);
add('lists',pages(part('- Wind\n- Water\n\n1. First\n2. Last'),after),styled);
add('ordered',pages(part('8. Lower banks\n9. Upper banks\n10. The ridge'),after),{
  bodyStyle:{orderedLists:{numberFormat:'upper-roman',color:{hex:'#006677',model:'hex'}}}});
add('custom',pages(short,after),{margins:{...margins(71,12,10,48),mirror:false}},{
  page:{...page,margins:{...margins(20,30,30,36),mirror:true}},layout:{layoutType:'single'}});
add('trim',pages(short,after),{}, {page:{...page,cutLines:{enabled:true,bleed:9,markOffset:6}}});
add('long',pages(one,part(Array.from({length:13},(_,i)=>'Paragraph '+(i+1)+' in the high hills.').join('\n\n')),after));
add('wrap',pages(one,part('A wide sheet opens the new part. '.repeat(7).trim()),after));
add('number',pages(':::numbering{start=13}',part(),after));
// Include the original invalid spelling as a separate validation control.
// The 1.x JS builder falls back to two columns for this unsupported value.
add('columns',pages(one,short,after),{}, {layout:{layoutType:'triple'}});
for(const writingMode of ['vertical-rl','vertical-lr'])add(writingMode,pages(one,short,after),{},{
  layout:{layoutType:'single',writingMode}});
const label=(content,id='legend')=>({kind:'text',id,content,fontFamily,fontSize:pt(10),
  overflow:'ellipsis-end',placement:{anchor:{to:'page',edge:'top-left'},offset:{x:pt(30),y:pt(17)},
  size:{width:'auto',height:'auto'}}});
const box={kind:'box',id:'band',style:{backgroundColor:{model:'hex',hex:'#223344'}},
  placement:{anchor:{to:'page',edge:'top-left'},size:{width:'fill',height:pt(45)}}};
const marks={footer:{elements:[{...label('{pageNumber} / {totalPages} {partNumber} {partTitle}'),
  placement:{anchor:{to:'container',edge:'top-left'}}}]}};
add('design',pages(one,short,after),{
  design:{elements:[box,label('Book {numberDecimal} / {titleText}')]},
},marks);
add('marks',pages(one,short,after),{},marks);
add('hidden-marks',pages(one,short,after),{page:false},marks);
add('palette',pages(one,part('The body.',' palette="accent=#882234"'),after),{
  design:{elements:[{...label('{number} {titleText}'),color:{model:'hex',paletteId:'accent',hex:'#142334'}}]},
},{...marks,colorPalette:[{id:'accent',name:'Accent',value:{model:'hex',hex:'#142334'}}]});
add('mirror-off',pages(one,short,after),{breakBefore:{parity:'even'},margins:{...plain.parts.margins,mirror:false}},
  {page:{...page,margins:{...margins(18,30,28,12),mirror:true}}});
add('three',pages(one,short,after),{}, {layout:{layoutType:'multiple',columnCount:3}});
if(process.argv.includes('--extended')){
  add('crop',pages(short,after),{},{page:{...page,cutLines:{enabled:true,bleed:pt(9),markOffset:pt(6),markLength:pt(8)}}});
  for(const n of [1,2,3,7,10,14,25]){
    const first=Array.from({length:n},(_,i)=>'Verse '+(i+1)+'.').join('\n\n');
    add('manual-'+n,pages(first,':::pagebreak',after));
    add('auto-'+n,pages(first,short,after));
    add('last-'+n,pages(first,':::pagebreak'));
  }
  for(const parity of breaks){
    const settings={breakBefore:{parity}};
    const number=':::numbering{startAt=13 format=upper-roman}';
    add('series-'+parity,pages(one,number,part(),after),settings,marks);
    add('force-marks-'+parity,pages(one,short,after),settings,marks);
  }
  add('series-at-start',pages(':::numbering{startAt=13}',part(),after),{},marks);
  add('series-at-end',pages(part(), ':::numbering{startAt=42}',after),{},marks);
  add('taller',pages(one,part(Array.from({length:24},(_,i)=>'Paragraph '+(i+1)+'.').join('\n\n')),after),
    {margins:margins(10,12,10,12)},{page:{...page,margins:margins(55,18,55,18)}});
  add('hidden-last',pages(one,part()),{page:false},marks);
  add('hidden-next',pages(one,part('hidden',' page="false"'),':::pagebreak',after),{},marks);
  add('hidden-two',pages(one,part('hidden'),part('other').replace('Foundations','Gorges'),after),{page:false},marks);
  add('hidden-and-visible',pages(one,part('hidden',' page="false"'),short.replace('III','IX'),after),{},marks);
  add('no-fields',pages(':::part\n:::',after));
  add('quoted',pages('Introduction.',short.replace('"Foundations"',"'  Reading between the lines  '"),after),{},marks);
  add('break-title',pages(one,short.replace('Foundations','High<br>Hills'),after),{},marks);
  add('title-wrap',pages(short.replace('Foundations','A chapter in the history of the green and high hills'),after),{},marks);
  add('title-auto',pages(short.replace('Foundations','A chapter in the history of the green and high hills'),after),
    {design:{elements:[{...label('{number} and {titleText}'),overflow:'wrap',align:'center',
      placement:{anchor:{to:'container',edge:'top'},offset:{y:pt(14)},size:{width:pt(145),height:'auto'}}}]}},marks);
  add('title-end',pages(short,after),{design:{elements:[{...label('{number} and {titleText}'),align:'right',
    placement:{anchor:{to:'container',edge:'top-right'},offset:{x:pt(-25),y:pt(12)},size:{width:pt(63),height:'auto'}}}]}},marks);
  add('title-override',pages(one,short,after),{},{headings:{levels:[{level:1,fontSize:pt(21),
    color:{model:'hex',hex:'#00aa77'},fontFamily:'EB Garamond',numberSeparator:' — ',lineHeight:{value:1.6,unit:'em'}}]}});
  add('verso',pages(one,short,after),{versoDesign:{elements:[box,label('Book {number} {titleText}')]},design:{elements:[label('Book {number}')] }},marks);
  for(const [key,n] of Object.entries({decimal:'14',roman:'xix',complex:'Part A',japanese:'第十二部',arabic:'٢١',persian:'۵',wide:'５',modern:'百一',zero:'0'})){
    add('substitution-'+key,pages(part().replace('III',n),after),{
      design:{elements:[label('{numberDecimal} / {numberRoman} / {titleText} / {pageNumber} / {totalPages}')]},
    });
  }
  add('colour-list',pages(part('1. First\n2. Last\n\n- Water'),after),
    {bodyStyle:{...styled.bodyStyle,orderedLists:{color:{hex:'#88221a',model:'hex'},separator:')',
      levels:[{level:1,numberFormat:'upper-roman'}]},unorderedLists:{bulletChar:'*',color:{hex:'#117733',model:'hex'}}}});
  add('palette-list',pages(one,part('', ' palette=" band=#EA2, bad=abcd ; ab-c : DDEEFF , skip=G00 white=#ffffff88"'),after),{
    design:{elements:[{...label('Page {pageNumber} — {titleText}'),color:{model:'hex',paletteId:'ab-c',hex:'#142334'}}]},
  });
}
assert.equal(new Set(rows.map(r=>r.key)).size,rows.length);

// Preserve rectangles in the 1.x flow frame. The native adapter maps
// the physical page once before comparison. Do not round the coordinates.
const rect=b=>[b.x,b.y,b.width,b.height];
const color=c=>c?.toLowerCase()??null;
function project(doc){
  const area=[],columns=[],folio=[],blank=[],parts=[],design=[],footer=[],lines=[],markers=[],source=[];
  for(const q of doc.pages){
    const info=q.partInfo;
    folio.push(q.pageLabel);
    area.push(rect(q.contentArea));
    columns.push(q.columns.map(c=>rect(c.bbox)));
    blank.push(q.blankForForce?'force':q.blankForParity?'parity':null);
    if(info)parts.push([q.index,info.number,info.title,info.palette??{},info.titleSourceStart,info.titleSourceEnd]);
    if(info)for(const e of q.openerBand?.blocks??[]){
      const value=e.kind==='text'?e.lines.map(l=>[l.text,l.xOffset,l.baselineY,l.width]):[];
      design.push([q.index,e.kind,e.elementId,rect(e.bbox),color(e.color??e.box?.backgroundColor),value]);
    }
    footer.push((q.footer?.blocks??[]).flatMap(e=>e.lines?.map(l=>l.text)??[]).join(''));
  }
  for(const b of doc.blocks){
    const n=b.pageIndex;
    source.push([n,b.sourceStart,b.sourceEnd]);
    for(const l of b.lines){
      lines.push([n,l.text,rect(l.bbox),l.baseline,Number(/([\d.]+)px/.exec(b.fontString)[1]),color(b.color)]);
    }
    if(b.bulletText)markers.push([n,b.bulletText,b.bulletOffsetX,b.bulletY,color(b.bulletColor)]);
  }
  return {area,columns,folio,blank,parts,design,footer,lines,markers,source};
}
const entries=process.argv.includes('--contents')?await import('./part-rows.mjs'):null;
const inspect=entries?.project??project;
for(const row of entries?entries.rows(plain):rows){
  const build=()=>p.buildDocument({markdown:row.markdown},row.config);
  const observed=inspect(build()),times=[];
  if(process.argv.includes('--measure')&&row.measure)for(let i=-5;i<101;i++){
    const start=performance.now(),doc=build(),ms=performance.now()-start;
    if(i>=0)times.push(ms);
    assert.deepEqual(inspect(doc),observed);
  }
  console.log(JSON.stringify({...row,observed,times}));
}
