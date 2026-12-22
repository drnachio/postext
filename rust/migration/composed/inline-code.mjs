// Compare the style of inline code without relying on a host font.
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
const fixtures='packages/postext-pdf/src/__tests__/fixtures/';
for(const [family,path] of [['EB Garamond'],['Open Sans'],
  ['Plex Arabic',fixtures+'bidi/IBMPlexSansArabic-Regular.ttf'],
  ['Plex Hebrew',fixtures+'bidi/IBMPlexSansHebrew-Regular.ttf'],
  ['Noto Serif JP',fixtures+'cjk/noto-serif-jp-vertical.ttf']]){
  for(const [w,s] of [[400,''],[400,'i'],[700,''],[700,'i'],...(family==='Open Sans'?[[600,'']]:[])]){
    const file=path??'packages/postext-cli/fonts/'+family.replace(' ','')+'-'+w+s+'.ttf';
    fonts.noteMeasuredFace(family,w,s?'italic':'normal',readFileSync(new URL(file,root)));
  }
}
const pt=value=>({value,unit:'pt'});
const em=value=>({value,unit:'em'});
const color=hex=>({model:'hex',hex});
const text=color('#15171c'),stroke=color('#d3d0c7'),paper=color('#eceae4');
const framed={fontSize:pt(7.6),color:text,background:paper,borderColor:stroke,borderWidth:pt(0.3),
  borderRadius:em(0.25),paddingX:em(0.25),paddingY:em(0.1)};
const body={fontFamily:'EB Garamond',fontSize:pt(12),lineHeight:pt(16),firstLineIndent:pt(0),
  textAlign:'left',snapToGrid:false,hyphenation:{enabled:false}};
const heading={fontFamily:'EB Garamond',levels:[{level:1,fontSize:pt(16),lineHeight:pt(22),breakBefore:{enabled:false}}]};
const rows=[];
const code=s=>'`'+s+'`';
const sample='Write '+code('echo')+' here.';
const phrase='Build with '+code('postext build --watch')+', round-trip with **Word ('+code('.docx')+
  ')** and **InDesign ('+code('.idml')+')**, embed the React viewer, or port catalogues with AI agents via **WebMCP** and '+code('postext-port')+'.';
function add(key,markdown=sample,opts={}){
  const {inline=framed,measure,config={},width=324,frame=false}=opts;
  const margins={top:pt(18),right:pt(18),bottom:pt(18),left:pt(18)};
  const cfg={locale:'en',layout:{layoutType:'single'},page:{width:pt(width+36),height:pt(364),dpi:72,margins},
    header:{elements:[]},footer:{elements:[]},headings:heading,bodyText:body,
    codeStyle:{fontFamily:'Open Sans',...(inline?{inline}:{})},...config};
  if(frame){
    cfg.pageTemplates=[{id:'p',frames:[{name:'text',width:pt(width),takes:'body'}]}];
    markdown='::::page{template=p}\n\n'+markdown+'\n\n::::';
  }
  rows.push({key,markdown,config:cfg,measure:measure??false});
}
add('ordinary',sample,{inline:null,measure:true});
add('plain-family',sample,{inline:{},measure:true});
add('explicit',sample,{measure:true});
add('empty-style',sample,{inline:{fontFamily:'EB Garamond'}});
add('framed-defaults',sample,{inline:{background:paper}});
add('border',sample,{inline:{borderColor:stroke}});
add('borderless',sample,{inline:{borderWidth:pt(4)}});
add('no-fill',sample,{inline:{paddingX:pt(4),paddingY:pt(2),fontSize:em(1.1),color:text}});
add('bold',sample,{inline:{...framed,bold:true}});
add('italic',sample,{inline:{...framed,italic:true}});
add('bold-italic',sample,{inline:{...framed,bold:true,italic:true}});
add('radius',sample,{inline:{...framed,borderRadius:pt(60)}});
add('tracking',sample,{config:{bodyText:{...body,letterSpacing:pt(0.4)}}});
add('overrides',sample,{inline:{...framed,fontFamily:'EB Garamond',fontSize:pt(15)}});
add('only',code('echo'));
add('first',code('echo')+' at dawn.');
add('last','Typing '+code('echo'));
add('comma','See ('+code('echo')+'), '+code('foo')+'.');
add('adjacent','x'+code('echo')+'y');
add('pair',code('echo')+' '+code('echo'));
add('separator',code('echo')+'/'+code('file')+'.');
add('emphasis','A *tiny '+code('echo')+'* with **'+code('echo')+'**.');
add('nested','A **small *'+code('echo')+'* here**.');
add('link','Try ['+code('echo')+'](https://example.org/) now.');
add('dash',code('postext-port'));
add('spaced',code('echo file path'),{measure:true});
add('padding','Type '+code(' echo ')+' here.');
add('double','Type '+code('echo  test')+' here.');
add('internal','Type '+code('echo --help')+' now.');
add('inside','A '+code('a<=b && x!=y')+' expression.');
add('literal','A '+code('*asterisk*')+' remains.');
add('accent','Call '+code('caf\u0065\u0301')+'.');
add('quote','Call '+code('"file"+\'a\'')+' then write.');
add('symbols',code('x::y')+' or '+code('a/b/c')+' in a link.');
add('heading','# A '+code('echo')+' heading');
add('callout',':::callout\n'+phrase+'\n:::');
add('first-frame',sample,{frame:true,measure:true});
add('frame-cards',phrase,{frame:true,width:157});
add('two-paragraphs',sample+'\n\n'+sample,{measure:true});
add('page-break',sample+'\n\n:::pagebreak\n\n'+sample);
add('guide',phrase,{width:157});
add('guide-same',phrase,{width:131,inline:{...framed,fontFamily:'EB Garamond'},config:{
  bodyText:{...body,fontSize:pt(8.3),lineHeight:pt(11.8)}}});
add('guide-justified',phrase,{width:143,config:{bodyText:{...body,textAlign:'justify'}}});
add('frame-justified',phrase,{frame:true,width:143,config:{bodyText:{...body,textAlign:'justify'}}});
for(const width of [54,67,86,103,127,148,191,242,300]){
  add('join-'+width,'Run '+code('echo build --watch')+' in the shell.',{width,measure:width===103});
  add('hyphen-'+width,'Set '+code('simp-chinese-informal')+' as notation.',{width});
}
for(const [name,fontFamily,s] of [['ar','Plex Arabic','مرحبا'],['he','Plex Hebrew','שלום'],['ja','Noto Serif JP','東京']]){
  for(const otherScripts of ['text','code']){
    add(name+'-'+otherScripts,'Use '+code('x('+s+')')+' here.',{inline:{...framed,otherScripts},config:{bodyText:{...body,fontFamily}}});
  }
}
add('rtl',sample,{config:{direction:'rtl'}});
add('vertical',sample,{config:{layout:{layoutType:'single',writingMode:'vertical-rl'}}});
add('multiple-languages',code('a東京b')+' and '+code('東京123'),{config:{bodyText:{...body,fontFamily:'Noto Serif JP'}}});
add('mixed','One '+code('echo')+' with $x$ and '+code('file')+'.');
add('ruby','A :ruby[sky]{rt="blue"} and '+code('echo')+'.');
add('no-code','Write echo in the space.');
add('repeated',Array(32).fill('Use '+code('echo')+' now.').join(' '),{width:218,measure:true});
// An edition can put text after a 'body' slot or in a named frame.
// Exercise the slot itself with an explicit fence.
for (const [key,content] of [['named',sample],['named-guide',phrase],
  ['named-heading','# A '+code('echo')+' heading'],['named-callout', ':::callout\n'+phrase+'\n:::']]){
  add(key,'::::page{template=p}\n:::frame{slot=text}\n'+content+'\n:::\n::::',{
    width:171,measure:key==='named',config:{pageTemplates:[{id:'p',frames:[{name:'text',width:pt(171),height:pt(316)}]}]}});
}
add('math-loaded','One '+code('echo')+' with $x$ and '+code('file')+'.');
// Read actual display positions separately. A natural segment advance
// does not say where the renderer places text after justification.
const placement=process.argv.includes('--placement')||process.argv.includes('--object-cells')||process.argv.includes('--cell-joins');
if(placement){
  const basic='echo now countryside end.';
  const inside=(key,content,options={})=>{
    const {width=160,config={},...other}=options;
    add(key,'::::page{template=p}\n:::frame{slot=text}\n'+content+'\n:::\n::::',{
      width,...other,config:{...config,pageTemplates:[{id:'p',frames:[{name:'text',width:pt(width),height:pt(316)}]}]}});
  };
  for (const [k,v] of [['factory',{}],['empty',{calloutStyles:[]}],
    ['local',{calloutStyles:[{id:'note',name:'Note'}]}],['specified',{calloutStyles:[
      {id:'note',name:'Note',body:{fontSize:pt(11),firstLineIndent:pt(3),lineHeight:pt(15)}}]}]]){
    for(const [target,put] of [['body',add],['frame',inside]]){
      const label='box-'+k+'-'+target;
      put(label,':::callout\necho now beside the trees in the village.\n:::',{
        width:148,config:v,inline:null,measure:k==='factory'});
    }
  }
  for(const [label,s] of [['spaces','Type '+code(' echo ')+' here.'],['double','Type '+code('echo  test')+' here.'],
      ['tab','Type '+code('echo\ttest')+' here.'],['edges','./'+code(' a  b ')+'.'],
      ['only',code(' echo ')],['blank','Type '+code('  ')+' end.'],['hyphen',code('v2-alpha beta')]]){
    add('plain-'+label,s,{inline:null});
    add('styled-'+label,s);
  }
  for(const width of [45,47,49.07,49.09,50,52,55,60,65,68,71,74,78,90,116]){
    for (const [label,s,extra,put] of [
      ['plain',basic,{},add],['strong','echo **now** countryside end.',{},add],
      ['tracked',basic,{maxJustifyTracking:30},add],
      ['greedy',basic,{optimalLineBreaking:false},add],['story',basic,{},inside],
      ['inline',code('echo')+' now countryside end.',{},add]]){
      put(label+'-line-'+width,s,{width,config:{bodyText:{...body,textAlign:'justify',...extra}},
        measure:width===60&&['plain','tracked','inline','story'].includes(label)});
    }
  }
  for(const [key,text] of [['final','echo now'],['forced','echo now'+String.raw`\\`+'\ncountryside end.'],
      ['wide','echo now countryside end.'],['long','echo now countryside end. '.repeat(5)]]){
    add(key+'-line',text,{width:key==='wide'?218:60,config:{bodyText:{...body,textAlign:'justify'}}});
  }
}
function placed(doc){
  const labels=[],spacing=[],paint=[];
  const blocks=doc.blocks.flatMap(b=>b.lines);
  const items=p.documentDisplayList(doc).flatMap(q=>q.items.filter(i=>i.kind==='text').flatMap(i=>i.lines));
  assert.equal(items.length,blocks.length);
  for(const [i,l] of blocks.entries()){
    const line=items[i];
    labels.push([l.text,l.bbox.x,l.bbox.y,l.bbox.width,l.bbox.height,l.baseline]);
    spacing.push([l.justifiedSpaceRatio??null,l.raggedSpaceRatio??null,l.letterSpacing??0]);
    const positions=[];
    for(const r of line.runs){
      if(r.namedStyle?.id==='__postext-code'){
        if(r.inline?.kind==='chip')positions.push([i,'code',r.x,r.inline.widthPx]);
      }else if(r.text==='now'){
        positions.push([i,'now',r.x,r.width]);
      }
    }
    paint.push(...positions);
  }
  const warnings=(doc.contentWarnings??[]).filter(v=>v.kind==='raggedLine').map(w=>w.ratio);
  return {labels,spacing,paint,warnings};
}
// The box, individual shaped advances and caret inputs can disagree
// even when all backends divide a word at exactly the same grapheme.
const forced=process.argv.includes('--forced');
if(forced){
  rows.length=0;
  const words={
    short:'countryside',kern:'AVATAR',pair:'Toffee',tail:'coastAV',ligature:'office',
    ffi:'affliction',accent:'étiquette',combining:'e\u0301tiquette',collapse:'classical',
    repeated:'AVATAR'.repeat(4),sentence:'ToffeeOfficeAVATARfictionalxyz',novel:'internationalization',
    dense:'officetoast'.repeat(4),caps:'THEQUICKBROWNFOX',serial:'1234567890123456789',
    numeric:'17.25×003:19,57.200',path:'1234567890123456789/890.10',
    long:'ToffeeOffice'.repeat(8),longer:'ToffeeOffice'.repeat(8)+'s',many:'AV'.repeat(100),
  };
  for (const [label,word] of Object.entries(words)){
    for(const width of [22,31,43.32,43.33,45,54,76,88,103]){
      const key=label+'-'+width;
      const measure=['short','ligature','novel','dense','long','longer','numeric','many'].includes(label)&&width===31;
      add(key,'echo '+word+' now.',{width,measure,config:{bodyText:{...body,textAlign:'justify'}}});
      rows.at(-1).config.page.height=pt(4096);
    }
  }
  for(const [name,word,extra] of [
    ['plain',words.short,{}],['greedy',words.short,{optimalLineBreaking:false}],
    ['bold','**'+words.short+'**',{}],['exception',words.short,{hyphenation:{enabled:true,exceptions:['coun-try-side']}}],
    ['protected','country\u00a0side',{}],['joined','country\u2060side',{}],
    ['arabic','المنشورات',{otherScripts:'Plex Arabic'}],
    ['soft','coun\u00adtry\u00adside',{}],['repeated',words.repeated,{}],['novel',words.novel,{}],
  ]){
    for(const width of [31,45,59]){
      for (const frame of [false,true]){
        add((frame?'frame':'story')+'-'+name+'-'+width,'echo '+word+' now.',{
          width,frame,measure:frame&&width===31&&['plain','bold','novel'].includes(name),
          config:{bodyText:{...body,textAlign:'justify',...extra}}});
      }
    }
  }
}
const joints=process.argv.includes('--joints');
if(joints){
  rows.length=0;
  const cases=await import('./word-joints.mjs');
  if(process.argv.includes('--slashes'))cases.slashes(add,body,process.argv.includes('--dictionary'),process.argv.includes('--ragged-dictionary'));
  else if(process.argv.includes('--zones'))cases.zones(add,body,pt);
  else if(process.argv.includes('--thresholds'))cases.thresholds(add,body);
  else cases.collect(add,body,pt);
}
const hanging=process.argv.includes('--hanging')?await import('./word-hangs.mjs'):undefined;
if(hanging){
  rows.length=0;
  if(process.argv.includes('--edges')) hanging.edges(add,body);
  else if(process.argv.includes('--divisions')) hanging.divisions(add,body);
  else hanging.collect(add,body);
}
const terminal=process.argv.includes('--terminal');
const trimmed=terminal||process.argv.includes('--trimmed')?await import('./trimmed-ends.mjs'):undefined;
if(trimmed){
  rows.length=0;
  if(terminal) trimmed.terminal(add,body,pt);
  else trimmed.collect(add,body,code);
}
const cuts=process.argv.includes('--break-info')?await import('./word-cuts.mjs'):undefined;
if(cuts){
  rows.length=0;
  cuts.collect(add,body,pt);
}
const directions=process.argv.includes('--directions')?await import('./line-directions.mjs'):undefined;
if(directions){
  rows.length=0;
  directions.collect(add,body,code,pt);
}
function forcedLines(doc){
  const words=[],ranges=[],boxes=[],paint=[],spacing=[],links=[];
  const printed=p.documentDisplayList(doc).flatMap(q=>q.items.filter(i=>i.kind==='text').flatMap(i=>i.lines));
  for (const block of doc.blocks)for(const l of block.lines){
    const i=words.length;
    words.push([block.pageIndex,l.text]);
    ranges.push([l.sourceStart,l.sourceEnd]);
    boxes.push([l.bbox.x,l.bbox.y,l.bbox.width,l.bbox.height,l.baseline]);
    spacing.push([l.justifiedSpaceRatio??null,l.raggedSpaceRatio??null,l.letterSpacing??0]);
    for(const run of printed[i].runs){
      paint.push([i,run.text,run.x,run.width]);
      if(joints&&run.href)links.push([i,run.text,run.x,run.width,run.href]);
    }
  }
  assert.equal(printed.length,words.length);
  return {words,ranges,boxes,paint,spacing,...(joints?{links}:{})};
}
// Compare an overwide number as text and as an identified resource field.
const numbers=process.argv.includes('--numbers');
if(numbers){
  rows.length=0;
  const cases={serial:'1234567890123456789',price:'3,600',regional:'3.600,25',signed:'−12.5',sign:'+4',
    exponent:'1.2e-3',positive:'12.3E+56',parentheses:'(€1,250.00)',temperature:'37\u00a0°C',percentage:'45%',
    mass:'12kg',speed:'120km/h',decade:'1990s',arabic:'١٢٬٥',quoted:'“3,600”,',decimal:'0.5',
    thin:'300\u2009000\u2009000',nbsp:'300\u00a0000\u00a0000',narrow:'300\u202f000\u202f000',
    closing:'12345.60!',scientific:'6.022e23',subunit:'183.20m²',money:'$2999.00',
    before:'COVID-19',date:'2026-11-13',paper:'A4',digit:'7',normal:'information',
    doi:'10.1006/ijhc.2001.0458',range:'1990–2000',version:'v1.2'};
  for (const [name,text] of Object.entries(cases)){
    for(const width of [24,36,55,120]){
      for (const [variant,make] of [['plain',t=>t],['strong',t=>'**'+t+'**']]){
        const sample='echo '+make(text)+' now.';
        const config={bodyText:{...body,textAlign:'justify'}};
        add(variant+'-'+name+'-'+width,sample,{width,config,
          measure:width===36&&['serial','parentheses','speed','nbsp'].includes(name)});
      }
    }
  }
  for(const [name,text] of Object.entries({serial:cases.serial,money:cases.money,nbsp:cases.nbsp,regional:cases.regional})){
    for(const width of [31,57]){
      const config={bodyText:{...body,textAlign:'left',hyphenation:{enabled:true}}};
      add('frame-'+name+'-'+width,'echo '+text+' now.',{width,frame:true,config,measure:name==='serial'&&width===31});
    }
  }
  for(const width of [120,160,216])for(const hyphenation of [false,true]){
    const settings={bodyFontFamily:'EB Garamond',headerFontFamily:'EB Garamond',bodyFontSize:pt(12),headerFontSize:pt(12),
      headerLetterSpacing:pt(0),lineHeight:pt(16),headerBold:true,cellPadding:pt(1),hyphenation};
    const config={tableStyle:settings,captionStyle:{fontFamily:'EB Garamond',fontSize:pt(12),lineHeight:pt(16),hyphenation}};
    const serial='12345678901234567890123456789012345678901234567890123456789';
    const matrix=[['A','B','C','D'],['1','3,600','21%','4,356,000.00'],['2','45%','45,680.80','3,600']];
    const table={id:'prices',typeId:'table',kind:'table',placement:{position:'here'},createdAt:0,updatedAt:0,
      caption:'T '+serial,note:'N '+serial,table:{model:{rows:matrix.map(r=>r.map(content=>({content}))),columnWidths:[1,1,1,1]}}};
    add('table-'+width+'-'+Number(hyphenation),'echo here.\n\n::resource{id="prices"}',{width,config,measure:width===160});
    rows.at(-1).resources=[table];
  }
}
function numberLines(doc){
  const words=[],ranges=[],ink=[],numbers=[],fields=[],warnings=[];
  for(const b of doc.blocks){
    if(b.resourceBlock)continue;
    for(const l of b.lines){
      words.push([b.pageIndex,l.text]);
      ranges.push([l.sourceStart,l.sourceEnd]);
      ink.push(l.bbox.width);
      if(l.numberOverflow)numbers.push([b.pageIndex,l.text]);
    }
  }
  for(const [page,p] of doc.pages.entries()){
    for(const block of p.columns.flatMap(c=>c.blocks).concat(p.floats??[])){
      const r=block.resourceBlock;
      if(!r)continue;
      for(const cell of r.table.cells){
        fields.push([page,cell.row,cell.col,cell.lines.map(l=>[l.text,!!l.numberOverflow])]);
      }
    }
  }
  for(const w of doc.contentWarnings??[])if(w.kind==='numberOverflow'){
    warnings.push([w.pageIndex,w.text,w.sourceStart,w.sourceEnd,w.resourceId??null,w.part??null,w.cell?.row??null,w.cell?.col??null]);
  }
  warnings.sort((a,b)=>JSON.stringify(a)<JSON.stringify(b)?-1:JSON.stringify(a)>JSON.stringify(b)?1:0);
  return {words,ranges,ink,numbers,fields,warnings};
}
function project(doc,source){
  if(cuts)return cuts.project(doc);
  if(trimmed)return process.argv.includes('--suffix')?trimmed.suffix(p,doc,source):trimmed.project(p,doc,source);
  if(directions)return directions.project(p,doc,source);
  if(hanging){
    const value=forcedLines(doc);
    if(process.argv.includes('--edges')||process.argv.includes('--divisions')){
      const warnings=(doc.contentWarnings??[]).filter(w=>w.kind==='raggedLine');
      assert.deepEqual(warnings.map(w=>w.ratio),value.spacing.map(s=>s[1]).filter(x=>x!=null));
    }
    return {...value,...hanging.geometry(p,doc,source)};
  }
  if(numbers)return numberLines(doc);
  if(forced||joints)return forcedLines(doc);
  if(placement)return placed(doc);
  const words=[],ranges=[],ink=[],chips=[],faces=[];
  for(const block of doc.blocks){
    for(const l of block.lines){
      const i=words.length;
      words.push([block.pageIndex,l.text]);
      ranges.push([l.sourceStart,l.sourceEnd]);
      ink.push([l.bbox.x,l.bbox.y,l.bbox.width,l.bbox.height,l.baseline]);
      let d=0;
      for(const s of l.segments??[]){
        const b=s.chip;
        if(b?.styleId==='__postext-code'){
          const c=v=>v?.toLowerCase()??null;
          chips.push([i,s.text,s.width,b.boxWidth,b.ascent,b.descent,b.paddingX,b.borderWidth,b.borderRadius,
            c(b.background),c(b.borderColor),c(b.color)]);
          const runs=b.runs.map(r=>{
            const [,weight,size,family]=/(\d+)\s+([\d.]+)px\s+(.+)/.exec(r.fontString);
            return [r.text,family.replaceAll('"',''),Number(weight),r.fontString.includes('italic'),Number(size),r.width];
          });
          faces.push([i,d,runs]);
        }
        d+=s.width;
      }
    }
  }
  return {words,ranges,ink,chips,faces};
}
if(process.argv.includes('--neighbours')){
  rows.length=0;
  (await import('./code-neighbours.mjs')).neighbours(add,body,heading,code);
}
if(process.argv.includes('--object-cells')){
  rows.length=0;
  const {cells,previewRows}=await import('./code-neighbours.mjs');
  cells(add,body,code,pt);
  const {previewInputs}=await import('./preview-inputs.mjs');
  previewRows(rows,previewInputs(path=>readFileSync(new URL(path,root)),true));
}
if(process.argv.includes('--cell-joins')||process.argv.includes('--cell-runs')){
  rows.length=0;
  (await import('./code-neighbours.mjs')).joinedCells(add,body,code,pt,process.argv.includes('--script-joins'));
}
const mathReady=process.argv.includes('--math-ready');
if(mathReady)await p.initMathEngine();
for(const row of rows){
  if(process.argv.includes('--suffix')&&!/-(em|nbsp)-/.test(row.key))continue;
  if(!mathReady&&row.key==='math-loaded')await p.initMathEngine();
  const build=()=>p.buildDocument({markdown:row.markdown,...(row.resources?{resources:row.resources}:{})},row.config);
  const observed=project(build(),row.markdown),times=[];
  // Keep the original division records pinned, including the first
  // timing sample. Time the 12 additional witnesses on request.
  const tail=process.argv.includes('--time-cuts')&&/^(twice-(18|23)|vowel-18)-/.test(row.key);
  if(process.argv.includes('--measure')&&(row.measure||tail))for(let i=-5;i<101;i++){
    const start=performance.now(),doc=build(),ms=performance.now()-start;
    if(i>=0)times.push(ms);
    assert.deepEqual(project(doc,row.markdown),observed);
  }
  console.log(JSON.stringify({...row,observed,times}));
}
