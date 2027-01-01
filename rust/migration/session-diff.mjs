// Compare in-process engines only. This is separate from tests against
// the 1.x TypeScript coordinator and its published interchange formats.
import {strict as assert} from 'node:assert';
import {mkdirSync,readFileSync,writeFileSync} from 'node:fs';
import {inflateSync} from 'node:zlib';
import {isDeepStrictEqual} from 'node:util';
import {createRequire} from 'node:module';
import {resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import {spawnSync} from 'node:child_process';
import {calloutCases} from './openers/session-fields.mjs';
import {columnCases} from './openers/session-columns.mjs';
import {sideCases} from './openers/session-side.mjs';
import {designCases} from './sections/session-cases.mjs';
import {replay} from './session-cases.mjs';
import {paragraphCases} from './session-paragraphs.mjs';
import {formulaCases} from './session-formulas.mjs';
import {cases as boxes} from './containers.mjs';
import {counterCases} from './composed/counter-cases.mjs';
import {previewCases,checkPredictionApi} from './composed/session-previews.mjs';
import {checkReadingApi} from './composed/session-readings.mjs';
import {keyCases,checkKeyApi} from './config/session.mjs';
import {checkDivisionApi} from './composed/session-word-cuts.mjs';
import {frameCases,checkFrameApi} from './composed/session-frames.mjs';
import {treeCases,checkTreeApi} from './tree/session-cases.mjs';
import {scholarlyCases} from './session-scholarly.mjs';
import {wordCases} from './session-word.mjs';
import {replayRust,requestsRust,repliesRust} from './session-rust.mjs';
import {entry,SessionLibrary,SessionError} from './session-client.mjs';

const require=createRequire(import.meta.url);
const [wasmPath,addonPath,pythonPath,sharedPath,...flags]=process.argv.slice(2);
if (!sharedPath) throw Error('Usage: session-diff.mjs module.wasm addon.node python3-path shared-library [--rust replay-program] [--browser] [--idml-import] [--mixed-pdf new-file.pdf] [--write-requests new-directory] [--check-replay directory]');
const wasm=readFileSync(wasmPath);
const module=await WebAssembly.compile(wasm);
assert.deepEqual(WebAssembly.Module.imports(module),[]);
const addon=new SessionLibrary(require(resolve(addonPath)));
const web=await SessionLibrary.fromWasm(module);
const fixture=relative=>readFileSync(new URL('../../'+relative,import.meta.url));
const book=fixture('docs/examples/open-bundle/lantern.postext');
const face=fixture('packages/postext-cli/fonts/EBGaramond-400.ttf');
const title=fixture('packages/postext-cli/fonts/OpenSans-700.ttf');
const data={book,face,title,example:'One word here.\n\nA naïve example with 🦉.',word:'Café',bad:'!',
  manifest:'{"version":2,"name":"X","id":"x","chapters":[{"file":"chapter.md","title":"Test"}]}'};
const font=[{op:'font',family:'EB Garamond'},'face'];
const header=[{op:'font',family:'Open Sans',weight:700},'title'];
const compose=[{op:'compose'}];
const config={layout:{layoutType:'single'},bodyText:{hyphenation:{enabled:false}}};
const first=[{op:'page',page:0,glyphs:true}];
const edit={op:'edit',chapter:0,start:0,end:3,unit:'utf16',revision:0};
data.printText='Árbol and **bold**.\n\n:::pagebreak\n\nLast.';
const printSettings={...config,page:{margins:{top:{value:2,unit:'mm'}}},
  print:{preflight:{minOfficeMargin:{value:8,unit:'mm'}}}};
const owl=data.example.indexOf('🦉');
data.braille=String.raw`Read $x^2+1$ and $\unknown{x}$.`;
data.article=fixture('packages/postext/src/jats/__fixtures__/article.md');
const deposit={name:'Test',email:'test@example.org',registrant:'Example',timestamp:'20261201090000',resourceUrl:'https://example.org/article'};
data.form='# Estimate\n\nTotal :chip[52.5]{style="field" field="row.price" format="currency"}.\n\nA [link](https://example.net).';
const sheet={...config,page:{cutLines:{enabled:true,bleed:9,markOffset:6,markLength:12}},
  chipStyles:[{id:'field',minWidth:{value:60,unit:'pt'}}]};
const proof={conformance:['pdfa-2u','pdfua-1'],viewerActions:false,colorSpace:'grayscale'};
data.equations='$x^2 + 1$ ici.\n\n$$\\frac{a}{b}\\tag{A}$$\n\n| Item | Cost |\n| :--- | ---: |\n| Tea | 12 |';
data.digit='2';
data.tableMd='::resource{id="hours"}';
data.spot=fixture('packages/postext/src/__tests__/raster/fixtures/src.png');
data.tableManifest=JSON.stringify({
  id:'data',version:2,name:'Data',locale:'en-us',configVersion:29,
  config:{...config,tableStyles:[{id:'academic',rules:'booktabs'}]},
  chapters:[{file:'table.md',title:'Table'}],
  resources:[
    {id:'hours',kind:'table',typeId:'table',caption:'Hours',
      table:{styleId:'academic',model:{headerRowCount:1,rows:[
        [{content:'Site'},{content:'Drawing'}],
        [{content:'Start',rowSpan:2},{content:'Red',align:'right',image:{resourceId:'spot',width:0.5}}],
        [{content:'Area $x^2$'}],
      ]}}},
    {id:'spot',kind:'bitmap',typeId:'figure',altText:'A red and blue dot',
      bitmap:{width:20,height:10,fileId:'spot.png',format:'png'}},
  ],
});
const equation={op:'equation',page:0,fragment:0,line:0,run:0,revision:0};
const digit={...edit,start:data.equations.indexOf('1$'),end:data.equations.indexOf('1$')+1};
data.archive=fixture('rust/crates/layout/tests/data/edge.pvdt');
data.unsignedArchive=Buffer.from(data.archive);
data.unsignedArchive[6]=0;
data.unsignedArchive.fill(0,8,16);
data.badArchive=data.archive.subarray(0,data.archive.length-1);
const px=value=>({value,unit:'px'});
const spreadDesign={
  page:{width:px(1000),height:px(1400)},layout:{layoutType:'single'},
  header:{elements:[]},footer:{elements:[]},
  bodyText:{textAlign:'center',fontFamily:'EB Garamond',fontSize:px(32),lineHeight:px(42),firstLineIndent:px(0)},
  pageTemplates:[{id:'p',spread:true,area:'trim',frames:[{
    name:'band',width:px(600),height:px(189),crossGutter:true,
    placement:{anchor:{to:'container',edge:'top-left'},offset:{x:px(700),y:px(113)}},
  }]}],
};
data.across='::::page{template=p spread topic="🦉"}\n:::frame{slot=band}\nA line on both pages.\n:::\n::::';
data.sample='A :swatch{color=#18ac size=8pt border=none} B';
const bandStart=data.across.indexOf('A line');
data.tasks='- [ ] Record the tide\n- [x] Check the time';
data.done='x';
data.arabicFace=fixture('packages/postext-pdf/src/__tests__/fixtures/arabic/amiri-subset.ttf');
data.japaneseFace=fixture('packages/postext-pdf/src/__tests__/fixtures/cjk/noto-serif-jp-vertical.ttf');
data.cascade='ABC السلام あいう end';
data.newEast='本。';
const eastStart=data.cascade.indexOf('あ');
const cases={
  cascade:[font,...[1,2,3,4].map(i=>[{op:'font',family:'Alias '+i},'face']),
    [{op:'font',family:'Arabic'},'arabicFace'],[{op:'font',family:'Japanese'},'japaneseFace'],
    [{op:'open',config},'cascade'],compose,first,
    [{op:'select',fromPage:0,toPage:1,selections:[{
      anchor:{chapter:0,utf16:eastStart},focus:{chapter:0,utf16:eastStart+3}}]}],
    [{...edit,start:eastStart,end:eastStart+3},'newEast'],first,[{op:'export',format:'pdf',pdf:proof}]],
  tasks:[font,[{op:'open',config},'tasks'],compose,first,
    [{op:'page',page:0}],[{...edit,start:3,end:4},'done'],first,
    [{op:'export',format:'pdf',pdf:proof}],[{op:'export',format:'svg'}]],
  across:[font,[{op:'open',config:spreadDesign},'across'],compose,
    [{op:'page',page:1,glyphs:true}],[{op:'page',page:2,glyphs:true}],
    [{op:'select',fromPage:2,toPage:3,selections:[{
      anchor:{chapter:0,utf16:bandStart},focus:{chapter:0,utf16:bandStart+21}}]}],
    [{op:'hit',page:2,x:12,y:132}],
    [{...edit,start:bandStart+2,end:bandStart+6},'word'],[{op:'page',page:2}],
    [{op:'fragment',page:1,fragment:0,glyphs:true}]],
  sample:[font,[{op:'open',config},'sample'],compose,first],
  archive:[[{op:'openCompact'},'archive'],[{op:'compactPage',page:0,archive:1}],
    [{op:'compactBlock',block:1,archive:1}],[{op:'compactField',field:'_wire',archive:1}],
    [{op:'open'},'book'],compose,[{op:'openCompact'},'badArchive'],[{op:'compactInfo',archive:1}],
    [{op:'compactDocument',archive:1}],[{op:'openCompact'},'archive'],[{op:'closeCompact',archive:1}],
    [{op:'compactPage',page:0,archive:2}],[{op:'closeCompact',archive:2}],
    [{op:'compactInfo',archive:2}],[{op:'summary'}],
    [{op:'openCompact'},'unsignedArchive'],[{op:'compactDocument',archive:3}],
    [{op:'compactDocument',archive:3}],[{op:'compactInfo',archive:3}]],
  tableObjects:[font,header,[{op:'file',name:'table.md'},'tableMd'],[{op:'file',name:'spot.png'},'spot'],
    [{op:'file',name:'preset.json'},'tableManifest'],[{op:'open',kind:'project'}],compose,first],
  equations:[font,header,[{op:'open',config},'equations'],compose,first,
    [equation],[{...equation,fragment:1}],[{...digit,op:'preview'},'digit'],[digit,'digit'],
    [equation],[{...equation,revision:1}],first,[{op:'diagnostics'}]],
  idml:[[{...font[0],redistributable:true},'face'],[{...header[0],redistributable:true},'title'],
    [{op:'open',config},'example'],[{op:'export',format:'idml'}],compose,
    [{op:'export',format:'idml'}],[{op:'companions'}],[{op:'exportDiagnostics'}],
    [{op:'export',format:'idml',embedFonts:true,idml:{text:'frames',lineBreaks:'reflow',spreads:'facing'}}],
    [{op:'companions'}],[{op:'companion',index:0}],[{op:'export',format:'idml',idml:{images:'invalid'}}],
    [{op:'export',format:'idml',maxBytes:48}],[{op:'companion',index:0}]],
  idmlBook:[font,header,[{op:'open'},'book'],compose,[{op:'export',format:'idml'}],
    [{op:'export',format:'idml',idml:{images:'link',spreads:'single'}}],[{op:'companions'}],[{op:'exportDiagnostics'}]],
  idmlMath:[font,header,[{op:'open',config},'equations'],compose,[{op:'export',format:'idml'}]],
  wordFonts:[[{...font[0],redistributable:true},'face'],[{...header[0],redistributable:true},'title'],
    [{op:'open',config},'example'],[{op:'export',format:'docx'}],
    [{op:'export',format:'docx',embedFonts:false}],compose,
    [{op:'export',format:'docx-facsimile'}],[{op:'exportDiagnostics'}],
    [{op:'export',format:'docx-semantic'}]],
  wordBook:[font,header,[{op:'open'},'book'],[{op:'export',format:'docx'}],
    compose,[{op:'export',format:'docx-facsimile'}]],
  word:[font,header,[{op:'open',config},'example'],
    [{op:'export',format:'docx-semantic'}],
    [{op:'export',format:'docx',word:{exportId:'review-X'}}],
    [{op:'export',format:'docx-facsimile'}],compose,
    [{op:'export',format:'docx-facsimile'}],[{op:'exportDiagnostics'}],
    [{op:'export',format:'docx',word:{includeSource:false}}],
    [{op:'export',format:'docx',word:{includeSouce:false}}],
    [{op:'export',format:'docx',word:{exportId:'review-X'}}]],
  checked:[font,[{op:'open',config:printSettings},'printText'],compose,
    [{op:'placeInBook',revision:0,start:{pageIndexOffset:9,pageNumbering:{startAt:12}}}],
    ...['office','press','cmyk'].map(scope=>[{op:'printChecks',scope,revision:1}])],
  press:[font,header,[{op:'open',config:sheet},'form'],compose,first,
    [{op:'export',format:'pdf',pdf:proof}],[{op:'exportDiagnostics'}],
    [{op:'export',format:'pdf',pdf:{conformance:['pdfa-4f','pdfua-2']}}],
    [{op:'export',format:'bits',pdf:proof,scholarly:{withPdf:true}}],[{op:'companions'}],
    [{op:'companion',index:0}],[{op:'export',format:'jats',pdf:proof,scholarly:{withPdf:true,package:'meca'}}]],

  scholarly:[[{op:'open'},'book'],[{op:'export',format:'jats',scholarly:{version:'1.3',tagSet:'archiving',assetDir:'media'}}],
    [{op:'companions'}],[{op:'companion',index:0}],[{op:'exportDiagnostics'}],
    [{op:'export',format:'bits',scholarly:{version:'2.1',package:'zip',packageName:'book'}}],[{op:'companions'}],
    compose,[{op:'export',format:'bits'}],[{op:'companion',index:0}],[{op:'exportDiagnostics'}]],
  citations:[[{op:'open'},'article'],[{op:'export',format:'jats',scholarly:{citationStyle:'configured'}}],
    [{op:'exportDiagnostics'}],[{op:'export',format:'bits',scholarly:{citationStyle:'configured'}}],
    [{op:'export',format:'jats',scholarly:{citationStyle:'broken'}}],[{op:'companions'}]],
  deposit:[[{op:'open'},'article'],[{op:'export',format:'jats',scholarly:{package:'meca',crossref:deposit}}],
    [{op:'companions'}],[{op:'companion',index:0}],[{op:'exportDiagnostics'}]],
  brailleText:[
    [{op:'brailleNormalize',text:'\t e\u0301\u00ad‐\ufffc‑\n \u200b'}],
    [{op:'brailleText',code:'es',grade:1,report:true,pieces:[{text:'234a'},{text:'e☃@øä☃'},{cells:'⠹⠀⠼'}]}],
    [{op:'brailleText',code:'fr',grade:1,pieces:[{text:'cæcum Æ'}]}],
    [{op:'brailleText',code:'ueb',grade:2,pieces:[{text:'th',italic:true},{text:'e',italic:true}]}],
    [{op:'brailleText',code:'es',grade:1,table:{id:'es',digits:{},letters:{a:'⠁⠃'}},pieces:[{text:'aa'}]}],
    [{op:'brailleWrap',width:5,first:2,runover:3,text:'⠁⠃⠉⠙⠑⠋',hyphen:'⠤'}],
    [{op:'brailleText',code:'es',grade:1,pieces:[{text:'a',cells:'⠃'}]}],
    [{op:'brailleText',code:'es',grade:1,pieces:[{text:'a'}]}]],
  braille:[[{op:'open',name:'Salt & Water'},'braille'],[{op:'export',format:'brf'}],[{op:'exportDiagnostics'}],
    [{op:'export',format:'pef',braille:{code:'fr',grade:2,duplex:true},metadata:{date:'2026-03-01',identifier:'id&<>'}}],
    [{op:'exportDiagnostics'}],[{op:'companions'}]],
  book:[[{op:'open'},'book'],compose,first,[{op:'page',page:1,glyphs:true}],[{op:'fonts'}],
    [{op:'spread',spread:0}],[{op:'diagnostics'}],[{op:'preflight'}],[{op:'review'}],
    ...['html','html-flow','epub','epub-fixed','svg'].map(format=>[{op:'export',format}]),
    [{op:'export',format:'svg',page:1}],[{op:'export',format:'unknown'}]],
  edit:[font,[{op:'open',config},'example'],compose,first,[{op:'offset',chapter:0,utf16:owl}],
    [{op:'caret',chapter:0,utf8:1}],[{op:'carets',page:0,fragment:0,line:0}],
    [{op:'hit',page:0,x:245,y:260}],[{op:'nearest',page:0,x:258,y:300}],
    [{op:'move',chapter:0,utf8:2,motion:'next'}],
    [{op:'select',selections:[{anchor:{chapter:0,utf8:1},focus:{chapter:0,utf16:18}}]}],
    [{...edit,start:owl+1,end:owl+2},'bad'],[{...edit,op:'preview'},'word'],[edit,'word'],[edit,'bad'],
    [{op:'summary'}],[{op:'diagnostics'}],[{op:'source',chapter:0}],[{op:'bundle'}],first],
  project:[font,[{op:'file',name:'chapter.md'},'example'],[{op:'file',name:'preset.json'},'manifest'],
    [{op:'open',kind:'project'}],compose,[{op:'block',chapter:0,block:0}],[{op:'page',page:0}]],
};
for(const [id,markdown,settings] of boxes){
  const key='frame-'+id;
  data[key]=markdown;
  cases[key]=[font,header,[{op:'open',config:settings},key],compose,first,[{op:'diagnostics'}],[{op:'review'}]];
  if(id==='split') cases[key].push([{op:'page',page:1,glyphs:true}]);
}
const {cases:citationPages}=await import('./citation-pages.mjs');
for(const [id,markdown,settings] of citationPages){
  const key='csl-'+id;
  data[key]=markdown;
  cases[key]=[font,header,[{op:'open',config:settings},key],compose,first,
    [{op:'diagnostics'}],[{op:'review'}],[{op:'export',format:'html-flow'}]];
}
data.hebrewFace=fixture('packages/postext-pdf/src/__tests__/fixtures/bidi/IBMPlexSansHebrew-Regular.ttf');
const directions=fixture('rust/migration/baseline/composed/directions-wasm.ndjson').toString('utf8').trim().split('\n').map(JSON.parse);
for (const {key,text,base,mode} of directions){
  const name='direction-'+key;
  data[name]=text;
  const settings={...config,direction:base,layout:{...config.layout,writingMode:mode},
    bodyText:{...config.bodyText,fontFamily:'EB Garamond',fontSize:px(24),lineHeight:px(36),firstLineIndent:px(0),textAlign:'left'}};
  cases[name]=[font,[{op:'font',family:'Arabic'},'arabicFace'],[{op:'font',family:'Hebrew'},'hebrewFace'],
    [{op:'font',family:'Japanese'},'japaneseFace'],[{op:'open',config:settings},name],compose,first];
}
const folios=fixture('rust/migration/baseline/composed/folios-wasm.ndjson').toString('utf8').trim().split('\n').map(JSON.parse);
for (const {key,markdown,config:settings,pages} of folios){
  const name='folio-'+key;
  data[name]=markdown;
  cases[name]=[font,[{op:'open',config:settings},name],compose,
    ...pages.map((_,page)=>[{op:'page',page}]),[{op:'diagnostics'}]];
}
const checkCounters=counterCases(cases,data,fixture);
data.weightText='Body text.';
data.weightEdit='S';
data.heavy=fixture('packages/postext-cli/fonts/EBGaramond-700.ttf');
for (const mode of ['default','nearest','css']) {
  const match=mode==='default'?{}:{fontMatching:mode};
  const design={...config,bodyText:{fontFamily:'Print',fontWeight:600},header:{elements:[]},footer:{elements:[]}};
  cases['weights-'+mode]=[[{op:'font',family:'Print',weight:500},'face'],[{op:'font',family:'Print',weight:700},'heavy'],
    [{op:'open',config:design,...match},'weightText'],compose,first,
    [{...edit,end:1},'weightEdit'],first,[{op:'export',format:'pdf',pdf:proof}]];
}
const checkParagraphs=paragraphCases(cases,data,fixture);
const checkKeys=keyCases(cases,data,fixture);
const checkDesigns=designCases(cases,data);
const checkCallouts=calloutCases(cases,data,font,header);
const checkColumns=columnCases(cases,data,font,header);
const checkSide=sideCases(cases,data,font,header);
const checkFrames=frameCases(cases,data,fixture);
const checkPredictions=previewCases(cases,data,fixture);
const admission=flags.includes('--idml-import')?await import('./idml/session-cases.mjs'):null;
admission?.addImports(data,cases,font,header);
// Preserve the established one-in-twelve page sample. Register new
// standalone probes below it so the existing books keep their places.
const checkTrees=treeCases(cases,data,font);
const checkFormulas=formulaCases(cases,data,font,config,compose,first);
const checkScholarly=scholarlyCases(cases,data);
const checkWord=wordCases(cases,data,addon,resolve(pythonPath));
const suite={cases,inputs:Object.fromEntries(Object.entries(data).map(([k,v])=>[k,Buffer.from(v).toString('base64')]))};
const reference=replay(addon,suite);
// A reply that is not the one of 1.x must not hide a difference between
// the hosts. It is told at the end, and the run fails.
const faults=[];
for(const check of [checkCounters,checkDesigns,checkCallouts,checkColumns,checkSide,checkFrames,checkPredictions,checkKeys,checkParagraphs,checkFormulas]){
  try{check(reference);}catch(error){faults.push(error);}
}
const treeFailures=checkTrees(reference);
checkScholarly(reference);
checkWord(reference);
for (const {key,pages,restarts,configWarnings,warnings} of folios){
  const records=reference['folio-'+key];
  assert.equal(records[2].pages,pages.length,key);
  const seen=records.slice(3,-1).map(p=>[p.number,p.numberFormat,p.label,p.id??null,p.explicitPageLabel,
    p.decorations.filter(d=>d.kind==='text').map(d=>d.line.text).join('')]);
  assert.deepEqual(seen,pages,key);
  assert.deepEqual(records.slice(3,-1).filter(p=>p.numberingRestart).map(p=>p.index),restarts,key);
  const diag=records.at(-1);
  const configNames=['unknownNumerals','unknownNumberFormat'];
  const pageNames=['duplicatePageId','duplicatePageLabel','pageLabelOutOfSequence'];
  assert.deepEqual(diag.filter(d=>configNames.includes(d.code)).map(d=>d.code),configWarnings,key);
  assert.deepEqual(diag.filter(d=>pageNames.includes(d.code)).map(d=>[d.code,d.page,d.source?.start.utf16??null,d.source?.end.utf16??null]),warnings,key);
}
const taskLines=value=>value.fragments.flatMap(f=>f.lines).filter(l=>l.role==='marker');
const initial=taskLines(reference.tasks[3]);
assert.deepEqual(initial.map(l=>[l.text,l.glyphCount,l.taskBox.checked]),[['☐',0,false],['☑',0,true]]);
assert.equal(initial[0].taskBox.tick,null);
assert.equal(initial[1].taskBox.tick.length,3);
assert.deepEqual(taskLines(reference.tasks[4]).map(l=>l.taskBox),initial.map(l=>l.taskBox));
assert.deepEqual(taskLines(reference.tasks[6]).map(l=>l.taskBox.checked),[true,true]);
const decode=item=>Buffer.from(item.base64,'base64');
for (const {key,levels,words,text} of directions){
  const replies=reference['direction-'+key];
  const lines=replies[6].fragments.flatMap(f=>f.lines);
  const shapes=[];
  for(const l of lines){
    for(const run of l.runs){
      for(const [gid,,,at] of l.glyphs.slice(...run.glyphs)){
        assert.equal(run.level,levels[at],key+' level at '+at);
        assert.ok(!/[\u061c\u200e\u200f\u202a-\u202e\u2066-\u2069]/u.test(text[at]),key);
        shapes.push([gid,at]);
      }
    }
  }
  for(const {start,word,glyphs} of words){
    const actual=shapes.filter(([,at])=>at>=start && at<start+word.length);
    assert.deepEqual(actual,glyphs,key+' '+word+' at '+start);
  }
}
for (const mode of ['default','nearest','css']) {
  const rows=reference['weights-'+mode];
  for (const [at,initial] of [[4,'Body text.'],[6,'Sody text.']]) {
    const lines=rows[at].fragments.flatMap(f=>f.lines);
    assert.equal(lines.map(l=>l.text).join(''),initial);
    const runs=lines.flatMap(l=>l.runs);
    assert.ok(runs.length>0&&runs.every(r=>r.weight===600&&r.font===(mode==='css'?1:0)));
  }
}
const cascade=reference.cascade;
assert.deepEqual(cascade.slice(0,7),[0,1,2,3,4,5,6]);
for (const index of [9,12]){
  const lines=cascade[index].fragments.flatMap(f=>f.lines);
  const fonts=new Set(lines.flatMap(l=>l.runs.map(r=>r.font)));
  assert.deepEqual(fonts,new Set([0,5,6]));
  const arabic=lines.flatMap(l=>l.runs.filter(r=>r.font===5).map(r=>{
    assert.equal(r.level,1);
    return l.glyphs.slice(...r.glyphs).map(g=>g[3]);
  }));
  assert.deepEqual(arabic,[[9,8,7,6,5,4]]);
  assert.ok(lines.every(l=>l.glyphs.every(g=>g[0]>0)));
  assert.ok(lines.some(l=>l.text.includes(index===9?'あいう':data.newEast)));
}
assert.ok(cascade[10].length>0);
assert.deepEqual(cascade[11].damage.map(d=>d.page),[0]);
const scriptPdf=decode(cascade[13]);
// Read this writer's indirect streams.
const objects=scriptPdf.toString('latin1');
function streams(pattern){
  return Array.from(objects.matchAll(pattern),([,id])=>{
    const start=objects.indexOf('\n'+id+' 0 obj\n');
    assert.ok(start>=0);
    const fields=objects.slice(start,objects.indexOf('\nstream\n',start));
    const offset=start+fields.length+8;
    const bytes=scriptPdf.subarray(offset,offset+Number(fields.match(/\/Length (\d+)/)[1]));
    return (fields.includes('/FlateDecode')?inflateSync(bytes):bytes).toString('ascii');
  });
}
const maps=streams(/\/ToUnicode (\d+) 0 R/g);
for (const code of ['0645','672C','3002']) assert.ok(maps.some(m=>m.includes('> <'+code+'>')),code);
const content=streams(/\/Contents (\d+) 0 R/g);
// The glyphs of the Arabic word go from left to right, each with its letter.
const letters=maps.map(m=>new Map(Array.from(m.matchAll(/^<(\w{4})> <(\w+)>$/gm),([,id,to])=>[id,to])));
const shown=content.flatMap(s=>Array.from(s.matchAll(/\[(<.*>)\] TJ/g),([,row])=>
  Array.from(row.matchAll(/<(\w+)>/g),([,ids])=>ids.match(/.{4}/g)).flat()));
assert.ok(shown.some(ids=>letters.some(map=>ids.map(id=>map.get(id)).reverse().join('')==='062706440633064406270645')));
const pdfCapture=flags.indexOf('--mixed-pdf');
if(pdfCapture>=0)writeFileSync(flags[pdfCapture+1],scriptPdf,{flag:'wx'});
const labelPdf=decode(reference.tasks[7]);
assert.ok(labelPdf.includes('/Subtype /Type3 '));
assert.ok(labelPdf.includes('<02> <2611>'));
assert.equal(decode(reference.tasks[8]).toString().match(/aria-label="☑"/g)?.length,2);
admission?.checkImports(reference,data,decode);
const cross=reference.across;
assert.equal(cross[2].pages,3);
assert.equal(cross[3].composed.template,'p');
assert.deepEqual(cross[3].composed.paintOrder,[0]);
assert.deepEqual(cross[3].composed.readingOrder,[0]);
assert.equal(cross[3].composed.attrs.topic,'🦉');
const topic=cross[3].composed.attrSources.topic;
assert.equal(topic.end.utf16-topic.start.utf16,2);
assert.equal(topic.end.utf8-topic.start.utf8,4);
const band=cross[3].composed.frames[0];
const facing=cross[4].composed.frames[0];
assert.deepEqual(band.fragments,[0,1]);
assert.deepEqual(facing.fragments,band.fragments);
assert.equal(facing.ownerPage,1);
assert.deepEqual(facing.offset,[-1000,0]);
assert.deepEqual(facing.source,band.source);
assert.equal(cross[4].fragments.length,0);
assert.equal(cross[5][0].ownerPage,1);
assert.equal(cross[6].ownerPage,1);
assert.equal(cross[6].target.caret.page,1);
assert.deepEqual(cross[7].damage.map(d=>d.page),[1,2]);
assert.deepEqual(cross[8].composed.frames[0].offset,[-1000,0]);
assert.equal(cross[9].lines[0].text,'A Café on both pages.');
assert.equal(reference.sample[3].fragments[0].lines[0].runs.find(r=>r.chip).chip.kind,'swatch');
assert.equal(reference.archive[0].archive,1);
assert.deepEqual(reference.archive[0],reference.archive[7]);
for(const i of [1,2,3]) {
  const part=decode(reference.archive[i]);
  assert.equal(part.subarray(0,4).toString(),'PVDT');
  assert.ok(part.length<data.archive.length);
}
assert.ok(decode(reference.archive[3]).includes('__proto__'));
assert.deepEqual(decode(reference.archive[8]),data.archive);
assert.equal(reference.archive[9].archive,2);
assert.deepEqual(reference.archive[1],reference.archive[11]);
const archiveFailures=[6,10,13];
for(const i of archiveFailures)assert.equal(reference.archive[i].failure,'archive');
assert.match(reference.archive[6].message,/checksum/);
for(const i of [10,13])assert.match(reference.archive[i].message,/expired/);
assert.equal(reference.archive[12],null);
assert.deepEqual(reference.archive[5],reference.archive[14]);
assert.equal(reference.archive[15].checksum,false);
assert.deepEqual(reference.archive[15],reference.archive[18]);
for(const i of [16,17])assert.deepEqual(decode(reference.archive[i]),data.archive);
for (const index of [3,6]) assert.ok(decode(reference.wordFonts[index]).includes('word/fonts/font1.odttf'));
for (const index of [4,8]) assert.equal(decode(reference.wordFonts[index]).includes('.odttf'),false);
assert.equal(reference.idml[3].failure,'layout');
assert.deepEqual(reference.idml[6],[]);
assert.equal(reference.idml[11].failure,'configuration');
assert.equal(reference.idml[12].failure,'limit');
assert.ok(reference.idml[9][0].name.startsWith('Document fonts/'));
assert.deepEqual(decode(reference.idml[10]),decode(reference.idml[13]));
for(const pkg of [reference.idml[5],reference.idml[8],reference.idmlBook[4],reference.idmlBook[5],reference.idmlMath[4]]){
  assert.ok(decode(pkg).includes('designmap.xml'));
  assert.ok(decode(pkg).includes('Stories/Story_'));
}
for (const index of [3,5]) assert.ok(decode(reference.wordBook[index]).includes('word/fonts/font1.odttf'));
for (const index of [3,4,7]) assert.ok(decode(reference.word[index]).includes('customXml/item1.xml'));
assert.equal(reference.word[5].failure,'layout');
assert.equal(decode(reference.word[9]).includes('customXml/'),false);
assert.equal(reference.word[10].failure,'configuration');
assert.deepEqual(decode(reference.word[4]),decode(reference.word[11]));
const office=reference.checked[4];
assert.deepEqual(office.pageNumbers,[12,13]);
assert.equal(office.pageIndexOffset,9);
assert.deepEqual(office.issues.map(i=>[i.kind,i.pageIndex]),[['officeMargin',9],['officeMargin',10]]);
assert.ok(reference.checked[5].issues.length>=office.issues.length);
assert.ok(reference.checked[6].issues.length>office.issues.length);
assert.equal(reference.press[4].cropMarks.length,8);
assert.notDeepEqual(reference.press[4].bounds,reference.press[4].trim);
assert.equal(decode(reference.press[5]).subarray(0,8).toString(),'%PDF-1.7');
assert.equal(decode(reference.press[7]).subarray(0,8).toString(),'%PDF-2.0');
assert.equal(reference.press[9][0].name,'book.pdf');
assert.deepEqual(decode(reference.press[5]),decode(reference.press[10]));
assert.ok(decode(reference.press[11]).includes('article.pdf'));
assert.match(decode(reference.scholarly[1]).toString(),/dtd-version="1.3"/);
assert.equal(reference.scholarly[2][0].name,'media/lantern.svg');
assert.deepEqual(decode(reference.scholarly[3]),decode(reference.scholarly[9]));
assert.deepEqual(reference.scholarly[6],[]);
assert.equal(decode(reference.scholarly[5]).subarray(0,2).toString(),'PK');
assert.equal(reference.deposit[2][0].name,'crossref.xml');
assert.match(decode(reference.deposit[3]).toString(),/<timestamp>20261201090000<\/timestamp>/);
assert.equal(reference.brailleText[0],' é-- ');
assert.match(reference.brailleText[1].cells,/^⠼⠃⠉⠙⠐⠁⠐⠑.*⠹⠀⠼$/);
assert.deepEqual(reference.brailleText[1].events,[['untranslated','☃'],['borrowed','@'],['untranslated','ø'],['accent','ä'],['untranslated','☃']]);
assert.equal(reference.brailleText[2].cells,'⠉⠜⠉⠥⠍⠀⠨⠜');
assert.equal(reference.brailleText[3].cells,'⠨⠂⠮');
assert.equal(reference.brailleText[4].cells,'⠁⠃⠁⠃');
assert.deepEqual(reference.brailleText[5],['⠀⠁⠃⠉⠤','⠀⠀⠙⠑⠋']);
assert.deepEqual(reference.brailleText[6],{failure:'configuration',message:'invalid setting: missing or invalid piece'});
assert.equal(reference.brailleText[7].cells,'⠁');
assert.equal(reference.braille[2][0].code,'braille.mathFallback');
assert.equal(reference.braille[4][0].code,'braille.gradeUnavailable');
assert.match(Buffer.from(reference.braille[3].base64,'base64').toString(),/<dc:identifier>id&amp;&lt;&gt;<\/dc:identifier>/);
assert.match(decode(reference.citations[1]).toString(),/\(Viruega &amp; Moral, 2011\)<\/xref>/);
assert.equal(reference.citations[4].failure,'configuration');
assert.match(reference['csl-auto'][4].fragments[0].lines[0].text,/Cole, 2020/);
assert.equal(reference['csl-auto'][4].fragments.filter(f=>f.generated?.kind==='bibliographyEntry').length,3);
assert.equal(reference['csl-notes'][4].fragments.filter(f=>f.generated?.kind==='citationNote').length,4);
const tf=reference.tableObjects[7].fragments.find(f=>f.object?.kind==='table');
assert.equal(tf.object.rules.kind,'booktabs');
assert.equal(tf.object.rules.rects.length,3);
assert.equal(tf.object.cells[3].image.alt,'A red and blue dot');
const last=tf.object.cells[4];
assert.equal(last.sourceColumn,0);
assert.equal(last.column,1);
assert.deepEqual(tf.lines[last.lines[0]].cell,[2,1]);
assert.equal(tf.lines[last.lines[0]].runs.find(r=>r.equation).equation.source,null);
const eq=reference.equations;
assert.equal(eq[4].fragments[0].lines[0].runs[0].equation.tex,'x^2 + 1');
assert.equal(eq[4].fragments[2].object.cells[3].sourceColumn,1);
assert.equal(eq[4].fragments[2].object.cells[3].alignment,'right');
assert.equal(eq[4].fragments[2].lines[3].cell[1],1);
assert.match(eq[5].mathml,/<msup>/);
assert.match(eq[6].mathml,/<mfrac>/);
assert.equal(eq[7].preservesFlow,true);
assert.equal(eq[8].reflow,'paragraph');
assert.equal(eq[9].failure,'stale-revision');
assert.equal(eq[10].tex,'x^2 + 2');
assert.equal(eq[11].fragments[0].lines[0].runs[0].equation.tex,eq[10].tex);
assert.equal(reference.book[1].pages,2);
assert.equal(reference.book[2].fragments[0].lines[0].text,'Chapter 1 Dusk');
assert.equal(reference.edit[11].failure,'invalid-position');
assert.equal(reference.edit[13].reflow,'paragraph');
assert.equal(reference.edit[14].failure,'stale-revision');
assert.equal(reference.book[15].failure,'unsupported');
for(const [group,items] of Object.entries(reference)){
  for(const [i,v] of items.entries()) {
    if (treeFailures.has(group+' '+i)) continue;
    if (group === 'brailleText' && i === 6 && v?.failure === 'configuration') continue;
    if (v?.failure === 'archive' && ((group === 'wordReturned' && [8, 9].includes(i)) ||
        (group === 'wordRecovered' && i === 4))) continue;
    if (group === 'video-art' && ((i === 9 && v?.failure === 'stale-revision') ||
        (i === 11 && v?.failure === 'invalid-position'))) continue;
    if (group === 'bundle-media' && i === 4 && v?.failure === 'resource') continue;
    if (group === 'literal-directives' && i === 6 && v?.failure === 'stale-revision') continue;
    if ((group === 'first-mention' || group === 'callout-overflow') && i === 8 && v?.failure === 'stale-revision') continue;
    if (group === 'section-design' && (i === 8 || i === 9) && v?.failure === 'stale-revision') continue;
    if (group.startsWith('keys-')&&i===8&&v?.failure==='stale-revision') continue;
    if (v?.failure && !(group.startsWith('reading-edit-')&&i===10&&v.failure==='stale-revision' || group==='importDelivery'&&[4,5].includes(i) || group==='archive'&&archiveFailures.includes(i) || group==='equations'&&i===9 || group==='book'&&i===15 || group==='edit'&&[11,14].includes(i) || group==='citations'&&i===4 || group==='word'&&[5,10].includes(i) || group==='idml'&&[3,11,12].includes(i))) {
      throw Error(group+' reply '+i+' failed: '+JSON.stringify(v));
    }
  }
}

// A build with other features has another name.
const unnamed=v=>v?.build?{...v,build:null}:v;
// Threads that measure ahead count their work twice. The rest is equal.
const uncounted=v=>v?.statistics?{...v,statistics:{...v.statistics,measured:null,reusedParagraphs:null}}:v;
function compare(name,candidate){
  let requests=0,total=0;
  const counts=[];
  assert.deepEqual(Object.keys(candidate),Object.keys(reference));
  for (const [group,items] of Object.entries(reference)) {
    const actual=candidate[group];
    assert.equal(actual.length,items.length);
    for(const [i,value] of items.entries()){
      requests++;
      if (value?.base64) {
        assert.ok(actual[i]?.base64!==undefined,name+' '+group+' '+i+' protocol difference');
        const a=Buffer.from(value.base64,'base64'),b=Buffer.from(actual[i].base64,'base64');
        total+=a.length;
        assert.ok(a.equals(b),name+' '+group+' '+i+' raw response differs');
      }else {
        if(isDeepStrictEqual(unnamed(actual[i]),unnamed(value)))continue;
        assert.deepEqual(uncounted(actual[i]),uncounted(value),name+' '+group+' '+i+' protocol difference');
        counts.push(group+' '+i);
      }
    }
  }
  console.log(name, Object.keys(cases).length,'sessions,',requests,'replies,',total,'binary bytes,',counts.length,'differences');
  if(counts.length)faults.push(Error(name+' counts measured or reusedParagraphs in another way: '+counts.join(', ')));
}
const program=flags.indexOf('--rust');
if(program>=0)compare('Rust',replayRust(resolve(flags[program+1]),suite,data));
compare('WASM',replay(web,suite));

const script=fileURLToPath(new URL('./session-ffi.py',import.meta.url));
const python=spawnSync(resolve(pythonPath),[script,resolve(sharedPath)],{
  encoding:'utf8',env:{...process.env,PATH:''},input:JSON.stringify(suite),maxBuffer:128*1024*1024,
});
if(python.status!==0) throw Error(python.error?.message??python.stderr);
compare('Python',JSON.parse(python.stdout));

// A second machine can run both clients without a JS installation.
// Verify the exact inputs before comparing replies from that machine.
for(const [i,flag] of flags.entries()){
  if(flag!=='--write-requests' && flag!=='--check-replay')continue;
  const dir=resolve(flags[i+1]);
  const inputs=[['cases.json',Buffer.from(JSON.stringify(suite))],['requests.bin',requestsRust(suite,data)]];
  if(flag==='--write-requests'){
    mkdirSync(dir);
    for(const [name,bytes] of inputs)writeFileSync(resolve(dir,name),bytes,{flag:'wx'});
    continue;
  }
  for(const [name,bytes] of inputs){
    assert.ok(readFileSync(resolve(dir,name)).equals(bytes),dir+' used different '+name);
  }
  compare(dir+' Rust',repliesRust(suite,readFileSync(resolve(dir,'rust.out'))));
  compare(dir+' Python',JSON.parse(readFileSync(resolve(dir,'python.json'),'utf8')));
}

assert.throws(()=>new SessionLibrary({}),e=>e.code==='version');
for(const library of [web,addon]){
  admission?.checkImportApi(library,data);
  checkFrameApi(library,face);
  checkReadingApi(library,fixture);
  checkPredictionApi(library,fixture);
  checkDivisionApi(library,fixture);
  checkKeyApi(library,face);
  await checkTreeApi(library,face,title);
  for(const [mode,expected] of [['nearest',0],['css',1]]) {
    const s=library.session();
    try {
      assert.equal(s.capabilities().fontMatching,true);
      s.registerFont(face,{family:'Print',weight:500});
      s.registerFont(data.heavy,{family:'Print',weight:700});
      const config={bodyText:{fontFamily:'Print',fontWeight:600},header:{elements:[]},footer:{elements:[]}};
      assert.throws(()=>s.open('Body.',{config,fontMatching:'invalid'}),e=>e.code==='configuration');
      s.open('Body.',{config,fontMatching:mode});
      s.compose();
      for(const revision of [0,1]){
        if(revision)s.edit({chapter:0,start:0,end:1,text:'S'});
        const runs=s.page(0,true).fragments[0].lines[0].runs;
        assert.ok(runs.length>0&&runs.every(r=>r.weight===600&&r.font===expected));
      }
    }finally{s.close();}
  }
  const a=library.session(),b=library.session();
  try{
    a.open(book);b.registerFont(face,{family:'EB Garamond'});
    b.open('One word here.',{config});
    assert.equal(a.compose().pages,2);assert.equal(b.compose().pages,1);
    assert.ok(a.fonts().length>0);
    assert.ok(b.carets(0,0,0).length>0);
    assert.equal(b.block(0,0).text,'One word here.');
    assert.equal(b.target('absent'),null);
    assert.equal(b.target('absent',true),null);
    assert.equal(a.capabilities().referencePlacement,true);
    const dusk=a.target('dusk');
    assert.ok(dusk && !('location' in dusk));
    assert.deepEqual(a.target('#sec:dusk',true),{...dusk,location:[0,0],pageLabel:a.page(0).label});
    assert.throws(()=>b.request('summary',{get revision(){b.close();return 0;}}),e=>e.code==='busy');
    assert.equal(b.request('summary',{op:'edit',version:999}).revision,0);
    const old=a.export('epub');
    assert.deepEqual(a.companions(),[]);
    assert.equal(b.preview({chapter:0,start:0,end:3,text:'Two'}).preservesFlow,true);
    assert.equal(b.edit({chapter:0,start:0,end:3,text:'Two'}).reflow,'paragraph');
    assert.equal(b.revision,1);assert.equal(a.revision,0);
    assert.equal(b.line(0,0,0).text,'Two word here.');
    assert.throws(()=>b.edit({chapter:0,start:0,end:1,text:'!',revision:0}),e=>e.code==='stale-revision');
    assert.throws(()=>b.edit({chapter:0,start:0,end:1,text:'\ud83e'}),e=>e.code==='invalid-position');
    assert.equal(a.page(0).fragments[0].lines[0].glyphs,undefined);
    assert.equal(a.fragment(0,0,true).lines[0].text,'Chapter 1 Dusk');
    assert.ok(old.length && Buffer.from(old).equals(decode(reference.book[11])));
  }finally{a.close();b.close();}
  assert.throws(()=>a.compose(),e=>e instanceof SessionError && e.code==='closed');

  const reader=library.session();
  try{
    reader.registerFont(face,{family:'EB Garamond'});
    reader.open(data.across,{config:spreadDesign});
    assert.equal(reader.compose().pages,3);
    const requested=reader.page(2);
    const view=requested.composed.frames[0];
    assert.equal(view.ownerPage,1);
    assert.deepEqual(view.offset,[-1000,0]);
    assert.equal(reader.fragment(view.ownerPage,view.fragments[0],true).lines[0].text,'A line on both pages.');
    assert.equal(reader.hit(2,12,132).ownerPage,view.ownerPage);
  }finally{reader.close();}
}
if(flags.includes('--browser')){
  const {inBrowser}=await import('./session-browser.mjs');
  const {chrome,worker}=await inBrowser(suite,wasm,entry);
  compare('Chrome',chrome);
  compare('Web Worker',worker);
}
for(const error of faults)console.error(error.message);
if(faults.length)throw Error(faults.length+' faults');
