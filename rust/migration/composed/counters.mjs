// Paper counters and their sources on the two original 1.x coordinators.
import assert from 'node:assert/strict';
import { chapterBreaks } from './chapter-breaks.mjs';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
const root=new URL('../../../',import.meta.url);
const require=createRequire(new URL('packages/postext-cli/package.json',root));
const load=name=>import(pathToFileURL(require.resolve(name)).href);
const p=await load('postext'),shaping=await load('postext/shaping');
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
await shaping.measureWithFontFiles({});
const family='Amiri';
for (const [weight,file] of [[400,'Regular'],[700,'Bold']]){
 const bytes=readFileSync(new URL('apps/web/public/presets/alf-layla/fonts/Amiri-'+file+'.ttf',root));
 for(const name of [family,'EB Garamond','Open Sans'])shaping.noteMeasuredFace(name,weight,'normal',bytes);
}
const pt=value=>({value,unit:'pt'});
const page={width:pt(400),height:pt(500),margins:{top:pt(30),bottom:pt(30),left:pt(30),right:pt(30)}};
const figure={id:'plate',typeId:'figure',kind:'bitmap',caption:'Plate',createdAt:0,updatedAt:0,
  bitmap:{fileId:'p.png',format:'png',width:120,height:60}};
const paragraph='Text Beta[^n] see :ref{id="plate"}.';
const parts=['# Alpha',paragraph,'1. One','2. Two','::resource{id="plate"}','# Gamma {startAt=٥}','Text Delta.','[^n]: Note Epsilon.'];
const markdown=parts.join('\n\n');
const config={locale:'ar',layout:{layoutType:'single'},page,
  bodyText:{fontFamily:family,hyphenation:{enabled:false}},
  headings:{levels:[{level:1,fontFamily:family,numberingTemplate:'{1}. ',breakBefore:{enabled:true}}]},
  header:{elements:[]},
  footer:{elements:[{kind:'text',id:'f',content:'{pageNumber}/{totalPages} {chapterNumber}',placement:{anchor:{to:'container',edge:'top-left'}}}]},
  resourceTypes:[{id:'figure',name:'Figure',pluralName:'Figures',shortLabel:'Fig.',numberingTemplate:'{h1}.{n}',resetOn:'h1',counterFormat:'decimal',captionPrefix:'Figure',refTemplate:'Fig. {n}',placement:'auto'}]};
const rows=[];
function add(key,overrides={},text=markdown,measure=false){
  const settings={...config,...overrides};
  const resources=text.includes('plate')?[figure]:[];
  rows.push({key,markdown:text,config:settings,resources,measure});
}
for(const locale of ['ar','ar-MA','fa','ur-IN','ps','en','ar-MA-u-nu-arab','fa-u-nu-latn'])
  add('lang-'+locale,{locale},markdown,['ar','fa','en'].includes(locale));
for(const numerals of ['latn','arab','arabext','auto','unknown'])add('override-'+numerals,{locale:'ar-MA',numerals});
for(const style of ['arabic','abjad','hijai','lower-roman','upper-alpha','persian','arabic-indic','roman-upper','a','A','i','I','lower-latin','arabic-abjad']){
  add('list-'+style,{orderedLists:{numberFormat:style,separator:'-',prefix:'No. '}},
    ['5. Alpha','1. Beta','1. Gamma'].join('\n\n'),style==='abjad');
}
for(const [key,text] of Object.entries({
  zero:'0. Alpha\n1. Beta',restart:'7. Alpha\n1. Beta\n\nAfter.\n\n1. Gamma',
  latin:'١. Alpha\n٢. Beta',persian:'۵) Alpha\n۶) Beta',mixed:'٣3. Alpha',
  consecutive:'8. Alpha\n9. Beta\n10. Gamma',wide:'99. Alpha\n100. Beta',prefix:'1. 35\n2. 4',
  nested:'1. Alpha\n   1. Beta\n   2. Gamma\n2. Last',overflow:'4000. Alpha\n4001. Beta',
  overflowAlpha:'4000. Alpha\n4001. Beta',
}))add('marker-'+key,key==='overflow'?{orderedLists:{numberFormat:'upper-roman'}}:{},text);
for(const style of ['decimal','arabic-indic','persian','lower-roman','upper-roman','upper-alpha','symbols','abjad','i','arabic-abjad']){
  add('note-'+style,{footnotes:{numberFormat:style,markerTemplate:'[{n}]'}},
    'Text[^a] and B[^b].\n\n[^a]: One.\n[^b]: Two.',style==='decimal');
}
for(const [key,extra] of Object.entries({
  default:{},inline:{markerPosition:'inline'},roman:{numberFormat:'lower-roman'},
  end:{placement:'end'},restart:{numbering:'page'},chapter:{numbering:'document'},arabic:{numberFormat:'arabic-indic'},
  literal:{markerTemplate:'1/{n}'},custom:{numberFormat:'symbols',symbols:['*','**']},
}))add('repeated-'+key,{footnotes:extra},
  'Text[^a] again[^a].\n\n:::pagebreak\n\nMore[^b].\n\n[^a]: Note A.\n[^b]: Note B.');
for(const [key,token] of Object.entries({
  plain:'{1}',dot:'{1}.',padded:'{1:01}',lower:'{1:i}.',upper:'{1:I}',latin:'{1:A}',
  literal:'Part 42 {1}',arabic:'{1:arabic-indic}',persian:'{1:persian}',word:'{1:abjad}',zero:''
})){
  const level={...config.headings.levels[0],numberingTemplate:token};
  add('heading-'+key,{headings:{levels:[level]}},parts.filter((_,i)=>[0,2,5,6].includes(i)).join('\n\n'),key==='padded');
}
for(const style of ['decimal','decimal-02','upper-roman','roman-upper','lower-alpha','abjad','persian','arabic-indic','upper-latin']){
  add('caption-'+style,{resourceTypes:[{...config.resourceTypes[0],counterFormat:style}]},markdown,style==='lower-alpha');
}
for(const [key,fields] of Object.entries({number:'{chapterNumber}',title:'{chapterTitle}',both:'{chapterNumber} {chapterTitle}',literal:'2/{chapterNumber}'})){
  add('running-'+key,{footer:{elements:[{...config.footer.elements[0],content:fields}]}},'# Alpha\n\nText.\n\n:::pagebreak\n\nMore.\n\n# Beta {startAt=۳}\n\nHere.');
}
for(const locale of ['ar','fa','en']){
  add('reference-'+locale,{locale},'# First {#near}\n\nSee :ref{id="later" style=number} p. :ref{id="later" style=pageNumber}.\n\n# Later {#later startAt=٧}\n\nFrom :ref{id="near" style=number}.');
}
const timed=process.argv.includes('--measure');
const breaking=process.argv.includes('--breaks');
function project(doc){
  const groups={heading:[],list:[],paragraph:[],note:[],caption:[],marker:[]};
  const add=(name,b,text)=>groups[name].push([b.pageIndex,text]);
  const sources=[],geometry=[];
  const blocks=new Set([...doc.blocks,...doc.pages.flatMap(p=>p.floats??[])]);
  for(const b of blocks){
    const words=b.lines.map(l=>l.text).join('');
    if(b.type==='resource'){
      add('caption',b,b.resourceBlock.captionLines.map(l=>l.text).join(''));
      continue;
    }
    const kind=b.footnoteNote!==undefined?'note':b.type==='listItem'?'list':b.type;
    assert.ok(Object.hasOwn(groups,kind),kind);
    add(kind,b,words);
    sources.push([kind,b.pageIndex,b.sourceStart,b.sourceEnd]);
    if(kind==='list'){
      add('marker',b,b.bulletText);
      const box=b.lines[0].bbox;
      geometry.push([b.bulletOffsetX,b.bulletY,...['x','y','width','height'].map(k=>box[k])]);
    }
  }
  const pages=doc.pages.map(page=>[page.pageLabel,(page.footer?.blocks??[]).flatMap(b=>b.kind==='text'?b.lines.map(l=>l.text):[]).join('')]);
  const data={pages,...groups,sources,geometry};
  if(breaking)data.blanks=doc.pages.map(page=>page.blankForForce?'force':page.blankForParity?'parity':null);
  return data;
}
const inputs=breaking?chapterBreaks(config):rows;
assert.equal(new Set(inputs.map(r=>r.key)).size,inputs.length);
for(const row of inputs){
  const build=()=>p.buildDocument({markdown:row.markdown,resources:row.resources},row.config);
  const observed=project(build()),times=[];
  if(timed&&row.measure)for(let i=-5;i<101;i++){
    const clock=performance.now(),doc=build(),dt=performance.now()-clock;
    if(i>=0)times.push(dt);
    assert.deepEqual(project(doc),observed);
  }
  console.log(JSON.stringify({...row,observed,times}));
}
