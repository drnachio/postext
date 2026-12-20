// Public 1.x document observations. Capture each host to a fresh file.
// Optional --size N generates a long, sectioned book. Reuse the exact
// Markdown and configuration printed here for the direct Rust call.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
const root=new URL('../../../',import.meta.url);
const require=createRequire(new URL('packages/postext-cli/package.json',root));
const load=name=>import(pathToFileURL(require.resolve(name)).href);
const p=await load('postext'),shaping=await load('postext/shaping');
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
await shaping.measureWithFontFiles({});
shaping.noteMeasuredFace('EB Garamond',400,'normal',readFileSync(new URL('packages/postext-cli/fonts/EBGaramond-400.ttf',root)));
const timed=process.argv.includes('--measure');
const arg=process.argv.indexOf('--size'),size=arg<0?0:Number(process.argv[arg+1]);
assert.ok(arg<0||[100,500,1000,5000].includes(size));
const px=value=>({value,unit:'px'});
const br=':::pagebreak';
const fixed=(attrs='',s='One.')=>'::::page{template=p '+attrs+'}\n:::frame{slot=body}\n'+s+'\n:::\n::::';
const num=attrs=>':::numbering{'+attrs+'}';
const join=(...text)=>text.join('\n\n');
const next=(...text)=>text.join('\n\n'+br+'\n\n');
const cases=[];
function add(key,locale,markdown='One.',numbering={},options={}){
  const {numerals,spread=false,fields='{pageNumber}/{totalPages}/{bookTotalPages}',measure=false}=options;
  const config={locale,layout:{layoutType:'single'},header:{elements:[]},
    bodyText:{fontFamily:'EB Garamond',hyphenation:{enabled:false}},
    footer:{elements:[{kind:'text',id:'num',content:fields,placement:{anchor:{to:'container',edge:'top-left'}}}]},
    ...numerals===undefined?{}:{numerals},
    ...(markdown.includes('::::page')?{pageTemplates:[{id:'p',...spread?{spread:true}:{},
      frames:[{name:'body',width:px(500),height:px(500)}]}]}:{}),
    page:{pageNumbering:numbering}};
  cases.push({key,markdown,config,measure});
}

if(size){
  const parts=[];
  for(let i=0;i<size;i++){
    if(i)parts.push(br);
    if(i%100===0)parts.push(num('format=lower-roman startAt=1'));
    if(i%100===5)parts.push(num('format=decimal startAt=1'));
    parts.push(i===size/2?'Local edit.':'One.');
  }
  add('book-'+size,'ar',parts.join('\n\n'),{},{measure:true});
}else{
  for(const locale of ['en','es','ar','ar-EG','ar-AE','ar-BH','ar-MA','ar-DZ','ar-TN','ar-LY','ar-MR','ar-EH',
    'ar_Arab_MA','fa','fa-IR','ps','ps-AF','ur','ur-IN','ur-PK','ur_Arab_IN','sd','ckb','fr','he','en-001',
    'ar-MA-u-nu-arab','fa-u-nu-latn','ur-IN-u-nu-arab','en-u-ca-gregory-nu-arabext',
    'ar-u-nu-thai','en-x-u-nu-arab','ar-Arab-EG-u-nu-latn','AR_arab_ly_U_NU_ARABEXT','  Fa_IR  ']){
    add('locale-'+locale.trim(),locale,next('One.','Two.'),{startAt:9},{measure:['ar','en','ar-MA-u-nu-arab'].includes(locale)});
  }
  for(const locale of ['ar','fa','en-u-nu-arab'])for(const numerals of ['auto','arab','latn','arabext','unlisted','Arab']){
    add('setting-'+locale+'-'+numerals,locale,'One.',{startAt:106},{numerals});
  }
  const styles=['decimal','arabic','1','upper-roman','lower-roman','roman-upper','roman-lower',' I ','i','a','A',
    'upper-alpha','lower-alpha','alpha-lower','alpha-upper','lower-latin','upper-latin','Lower-RoMan',
    'arabic-alphabetic','arabic-alpha','urdu','maghrebi-abjad','cjk-ideographic','〇','①','甲','子','１',
    '壱','あ','ア','い','イ','١','۱','أبجد','أبتث',...p.EAST_ASIAN_NUMERAL_STYLES,...p.ARABIC_NUMERAL_STYLES,
    ...p.CYRILLIC_NUMERAL_STYLES,'unknown','decimal-02','roman','arab','Roman'];
  for(const format of styles)add('format-'+format.trim(),'ar','One.',{format,startAt:17});
  for(const locale of ['zh','zh-Hans','zh-Hant','zh-TW','zh-HK','ja-JP','en']){
    for(const format of ['一','壹'])add('han-'+locale+'-'+format,locale,'One.',{format,startAt:219});
  }
  for(const locale of ['ru','uk','be','bg','sr','mk','en']){
    for(const format of ['а','А'])add('letter-'+locale+'-'+format,locale,'One.',{format,startAt:24});
  }
  const article='---\narticle:\n  fpage: "479"\n---\nOne.';
  add('article','fa',article);
  add('article-opt-out','fa',article,{fromArticle:false});
  add('article-explicit','ar',article,{startAt:17});
  add('empty-number','ar',next('One.','Two.','Three.'),{startAt:-1});
  add('zero-explicit','ar',next('One.','Two.'),{format:'persian',startAt:0});
  add('roman-alpha','en',next('One.',join(num('format=alpha-upper'),'Two.'),'Three.'),{format:'I',startAt:25});
  add('section','ar',next('One.',join(num('format=lower-roman startAt=8'),'Two.'),
    join(num('format=decimal-02'),'Three.'),join(num('startAt=3'),'Four.'),join(num('format=arabic'),'Five.')),{},{measure:true});
  add('format-only','fa',next('One.',join(num('format=I'),'Two.'),join(num('format=decimal'),'Three.')),{startAt:11});
  add('content','en',next(join('One.',num('format=i startAt=8'),'Same page.'),'Two.','Three.'));
  add('deferred','ar',join('One.',num('startAt=7'),'Same page.'));
  add('pending','ar',join(num('format=i'),num('startAt=6'),'One.',br,'Two.'));
  add('odd','ar',join('One.',num('format=I startAt=6'),':::pagebreak{parity=odd}','Two.','',br,'Three.'));
  add('invalid-start','es',next('One.',join(num('format=I startAt=-8'),'Two.'),join(num('startAt=0'),'Three.')));
  add('native-start','ur-IN',join(num('startAt=۲۷'),'One.',br,num('startAt=١٥'),'Two.'));
  const pages=(values,options)=>values.map((v,i)=>fixed('id='+(options?.ids?.[i]??'id'+i)+(v==null?'':' label="'+v+'"'))).join('\n\n');
  add('literals','ar',pages([null,'Front','',null,'10','xii','Title 3','١١',null]),{startAt:7},{measure:true});
  add('decimal-labels','en',pages([null,'2','3','009','000','10','VIII','ix','IIII','Iv','IX',null]));
  add('duplicate','en',pages(['1','3','3','front','front','','7'],{ids:['same','same']}));
  add('label-restart','en',join(fixed('label="12"'),num('startAt=35'),fixed('label="35"'),fixed('label="36"')));
  add('combined','fa',join('Introduction.',num('format=i startAt=19'),fixed('id=title label="A"'),fixed('id=body'),num('format=decimal'),'Next.'),{},{measure:true});
  for(const label of ['','Front','8','iv','IX','01','٣','MMMCMXCIX']){
    add('spread-'+(label||'blank'),'ar',fixed('id=map spread label="'+label+'"'),{startAt:5},{spread:true});
  }
  add('number-field','ar',pages([null,'Front','',null]),{},{fields:'{pageNumber}'});
  add('total-field','fa',pages([null,null,null]),{},{fields:'{totalPages}'});
  add('book-total-field','ar',pages([null,null,null]),{},{fields:'{bookTotalPages}'});
  add('template-literal','ar',pages(['{totalPages}','Part 4','12']),{},{fields:'{pageNumber}'});
}
assert.equal(new Set(cases.map(c=>c.key)).size,cases.length);
const configIssues=new Set(['unknownNumerals','unknownNumberFormat']);
const pageIssues=new Set(['duplicatePageId','duplicatePageLabel','pageLabelOutOfSequence']);
function view(doc){
  const pages=doc.pages.map(page=>[page.pageNumberValue,page.pageNumberFormat,page.pageLabel,
    page.id??null,page.explicitPageLabel===true,
    page.footer?.blocks?.filter(b=>b.kind==='text').map(b=>b.lines.map(l=>l.text).join('')).join('')??'']);
  return {pages,restarts:doc.pageNumberRestarts??[],
    configWarnings:(doc.configWarnings??[]).filter(w=>configIssues.has(w.kind)).map(w=>w.kind),
    warnings:(doc.contentWarnings??[]).filter(w=>pageIssues.has(w.kind)).map(w=>[w.kind,w.pageIndex,w.sourceStart??null,w.sourceEnd??null])};
}
for(const c of cases){
  const build=()=>p.buildDocument({markdown:c.markdown},c.config);
  const doc=build(),data=view(doc),times=[];
  if(size)assert.equal(data.pages.length,size);
  if(timed&&c.measure)for(let i=-5;i<101;i++){
    const t=performance.now(),again=build(),dt=performance.now()-t;
    if(i>=0)times.push(dt);
    assert.deepEqual(view(again),data);
  }
  console.log(JSON.stringify({...c,...data,times}));
}
