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
const placement=process.argv.includes('--placement');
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
function forcedLines(doc){
  const words=[],ranges=[],boxes=[],paint=[],spacing=[];
  const printed=p.documentDisplayList(doc).flatMap(q=>q.items.filter(i=>i.kind==='text').flatMap(i=>i.lines));
  for (const block of doc.blocks)for(const l of block.lines){
    const i=words.length;
    words.push([block.pageIndex,l.text]);
    ranges.push([l.sourceStart,l.sourceEnd]);
    boxes.push([l.bbox.x,l.bbox.y,l.bbox.width,l.bbox.height,l.baseline]);
    spacing.push([l.justifiedSpaceRatio??null,l.raggedSpaceRatio??null,l.letterSpacing??0]);
    for(const run of printed[i].runs)paint.push([i,run.text,run.x,run.width]);
  }
  assert.equal(printed.length,words.length);
  return {words,ranges,boxes,paint,spacing};
}
function project(doc){
  if(forced)return forcedLines(doc);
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
for(const row of rows){
  if(row.key==='math-loaded')await p.initMathEngine();
  const build=()=>p.buildDocument({markdown:row.markdown},row.config);
  const observed=project(build()),times=[];
  if(process.argv.includes('--measure')&&row.measure)for(let i=-5;i<101;i++){
    const start=performance.now(),doc=build(),ms=performance.now()-start;
    if(i>=0)times.push(ms);
    assert.deepEqual(project(doc),observed);
  }
  console.log(JSON.stringify({...row,observed,times}));
}
