// Figures and tables that only the notes at the end of a chapter name, words
// of a `:::figure` that cite a work, and readings over marks and references
// (#2803), as cases for `reference.mjs` and `examples/document_tree.rs`.
//   node named-cases.mjs OUT
// `sample.py REFERENCE NATIVE 0 OUT KEY...` with every key makes `named-sample.json`.
import {writeFileSync} from 'node:fs';
const made={createdAt:0,updatedAt:0};
const figure=(id,caption,more={})=>({id,typeId:'figure',kind:'bitmap',caption,bitmap:{fileId:`${id}.png`,format:'png',width:400,height:200},...made,...more});
const table=(id,caption,cell='12',more={})=>({id,typeId:'table',kind:'table',caption,table:{model:{headerRowCount:1,rows:[[{content:'Name'},{content:'Mass'}],[{content:'Salt'},{content:cell}]]}},...made,...more});
const resources=[figure('map','A map'),figure('plan','A plan',{note:'Drawn by hand.'}),figure('tree','A tree'),table('tab','Values'),
  figure('wide','A wide one',{placement:{span:'page'}}),figure('top','At the head',{placement:{position:'top'}}),
  figure('foot','At the foot',{placement:{position:'bottom'}}),figure('near','Near',{placement:{position:'paragraph'}}),
  figure('here','Here',{placement:{position:'here'}}),figure('side','Side',{placement:{span:'side'}}),
  figure('names','As :ref{id="nobody"} shows',{note:'See :ref{id="nobody"} and :ref{id="missing"}.'}),figure('nobody','Not named'),
  table('cells','Cells','As :ref{id="nobody"}')];
const words=n=>`${Array(n).fill('the river carries fine sand along the bank where the older houses stand and the road turns north').join(' ')}.`;
const end={placement:'chapterEnd'};
const cases=[];
const add=(key,markdown,config,used=resources)=>cases.push({key,markdown,config,resources:used.filter(r=>markdown.includes(`"${r.id}"`)||r.id==='nobody'&&/"(names|cells)"/.test(markdown))});
const notes='# One\n\nA text[^a] with two[^b] calls.\n\n'+words(4)+'\n\n[^b]: Second :ref{id="tab"} and :ref{id="tree"}.\n\n[^a]: Note :ref{id="map"} here.\n';
for(const layoutType of ['single','double','oneAndHalf']){
  const config={footnotes:end,layout:{layoutType}};
  add(`notes ${layoutType}`,notes,config);
  add(`chapters ${layoutType}`,`# One\n\nA text[^a] calls.\n\n${words(6)}\n\n# Two\n\nMore[^b] :ref{id="plan"}.\n\n${words(2)}\n\n[^a]: Note :ref{id="map"} here.\n\n[^b]: Second :ref{id="tab"} and :ref{id="map"}.\n`,config);
}
for(const id of ['wide','top','foot','near','here','side'])
  add(`placed ${id}`,`# One\n\nA text[^a] calls.\n\n${words(8)}\n\n[^a]: Note :ref{id="${id}"} here. ${words(1)}\n`,{footnotes:end,layout:{layoutType:id==='side'?'oneAndHalf':'double'}});
add('aligned with the text',notes,{footnotes:{...end,chapterEndAlign:'text'},layout:{layoutType:'single'}});
add('named in the text too',`Text :ref{id="map"} and[^a] :ref{id="near"}.\n\n${words(3)}\n\n[^a]: Note :ref{id="near"} :ref{id="tab"} :ref{id="map"}.\n`,{footnotes:end});
add('a note of a note',`Text[^a].\n\n${words(3)}\n\n[^a]: Note :ref{id="tree"} and[^b].\n\n[^b]: Nested :ref{id="map"}.\n`,{footnotes:end});
add('foot of the column',`Text[^a] :ref{id="tree"}.\n\n${words(3)}\n\n[^a]: Note :ref{id="map"} and :ref{id="tree"}.\n`,{});
add('list of figures',`:::toc{of="figure"}\n:::\n\n# One\n\nText[^a] :ref{id="plan"}.\n\n${words(2)}\n\n[^a]: Note :ref{id="tree"}.\n\n# Two\n\nMore.\n`,{footnotes:end});
const pageTemplates=[{id:'t',frames:[{name:'main',flow:true,rect:{x:0,y:0,width:100,height:120}},{name:'foto',rect:{x:0,y:125,width:60,height:60}}]}];
const composed='One[^b].\n\n::::page{template="t"}\nFlow[^a] :ref{id="plan"}.\n\n:::frame{slot="foto"}\nIn a frame\n:::\n::::\n';
const composedNotes='\n[^a]: N :ref{id="map"}.\n\n[^b]: M :ref{id="tree"}.\n';
add('composed page last',composed+composedNotes,{footnotes:end,pageTemplates});
add('text after a composed page',`${composed}\nNext.\n${composedNotes}`,{footnotes:end,pageTemplates});
add('nobody names it','Text :ref{id="names"} and :ref{id="cells"}.\n',{});
const works=`:::references
- id: ann
  type: book
  title: Salt
  author: [{family: Ann, given: Mary}]
  issued: {year: 2020}
- id: bob
  type: book
  title: Iron
  author: [{family: Bob, given: Tom}]
  issued: {year: 2019}
:::

`;
const citing=[figure('map','Theirs of [@ann]',{note:'Theirs, [@ann].',altText:'Theirs'}),table('tab','Theirs of [@ann]','12',{note:'Theirs, [@ann].'}),figure('tree','Of [@ann]')];
const own='One [@bob] :ref{id="map"} :ref{id="tab"} :ref{id="tree"}.\n\n:::figure{resource="map" caption="Mine of [@bob]" note="After [@bob, p. 3]" alt="Hills"}\n:::\n\n:::figure{resource="tab" caption="Mine"}\n::note[Of @bob]\n:::\n';
for(const style of ['apa','ieee','chicago-notes-bibliography'])add(`words of ${style}`,works+own,{citations:{style}},citing);
const readings=[
  ['emphasis in a base','A{*漢*字|x}b{漢**字b**|x y}c*b{漢|x}c*d。'],
  ['emphasis over a base','A*b{漢*字|x}c*d **e{漢字|y}f**。'],
  ['references in a base','A{漢:ref{id="tree"}|x}b{漢:ref{id="map"}|x}:ref{id="tree"}。'],
  ['bars in a base','A{漢\\|字|x}b{漢\\|字}c{漢字|x\\|y|z}。'],
];
for(const [key,markdown] of readings)add(key,`${markdown}\n`,{locale:'ja'});
writeFileSync(process.argv[2],JSON.stringify({cases}));
console.log(cases.length,'cases');
