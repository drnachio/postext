// Word source and table fixtures. Exercise implicit placement separately
// from explicit placement, a repeated reference and an unreferenced asset.
import {mediaStories,mediaOptions} from './word-images.mjs';
export {mediaOptions};
const picture=mediaStories.find(s=>s.id==='pic-caption');
const table=(rows,attrs={})=>({
  id:'hours',kind:'table',typeId:'table',caption:'Hours of *light*.',createdAt:0,updatedAt:0,
  table:{model:{headerRowCount:1,rows:rows.map(r=>r.map(c=>typeof c==='string'?{content:c}:c))}},
  ...attrs,
});
const a=table([['Season','At'],['Winter','17:00'],['Summer','21:30']]);
const explicit='::resource{id="hours"}';
const ref='See :ref{id="hours"}.';
const numbered={headings:{levels:[{level:1,numberingTemplate:'Chapter {1}',breakBefore:{enabled:false}},
  {level:2,numberingTemplate:'{1}.{2}',numberSeparator:'. ' }]}};
const make=(id,markdown,resources=[a],config={})=>({
  id:'tbl-'+id,resources,config,files:resources.some(r=>r.id==='pic')?picture.files:{},
  chapters:[{id:'one.md',title:'Dawn',markdown}],
});
export const mediaStoriesForTables=[
  make('body','Start.\n\n'+explicit+'\n\nEnd.'),
  make('auto',ref+'\n\nNext.\n\n'+ref),
  make('ahead',ref+'\n\nA row.\n\n'+explicit+'\n\n'+ref),
  make('unseen','Just text.'),
  make('double',explicit+'\n\n'+explicit),
  make('picture','See :ref{id="pic"}.\n\nA paragraph.',picture.resources),
  make('automatic-picture','See :ref{id="pic"}.\n\nA paragraph.',picture.resources.map(r=>({...r,placement:{position:'bottom'}}))),
  make('pair','See :ref{id="pic"} and :ref{id="hours"}.\n\nFinal.',[a,...picture.resources]),
  make('headed','# Part\n\nSee :ref{id="pic"}.\n\n## Section\n\n'+ref,[a,...picture.resources],numbered),
  make('markup',explicit,[table([['Name','Value'],['A **bold** word','*Italic*'],['اَلْيَوْم','新しい 🐦'],['$x^2$','[Link](https://example.net)']],{note:'Data from **2026**.'})]),
  make('merge',explicit,[table([[{content:'Days',colSpan:2},{content:'',hiddenBy:{row:0,col:0}},'Lit'],
    [{content:'Winter',rowSpan:2},'Fri','5'],[{content:'',hiddenBy:{row:1,col:0}},'Sat','6']])]),
  make('width',explicit,[table([['A','B'],['1','Supercalifragilisticexpialidocious'],['2','Small']])]),
  make('ragged',explicit,[table([['First','Second','Third'],['City'],['','Time','']])]),
  make('header',explicit,[table([['A','B'],[{content:'Left',isHeader:true,background:'#CDFDEC'},{content:'Right',align:'right'}]])]),
  make('pipe','| Time | Place |\n| :--- | ---: |\n| 8 | Home |\n| 10 | Street |',[]),
];

export const cellStories=[
  make('bold',explicit,[table([['Site','Hours'],['A **bold** word','*Italic*']])]),
  make('links',explicit,[table([['Name','URL'],['Paris','[Link](https://example.net)']])]),
  make('note',explicit,[{...a,note:'Data from **2026**.'}]),
  make('figure-note','::resource{id="pic"}',picture.resources.map(r=>({...r,note:'Blue and *red*.'}))),
  make('stops',explicit,[table([['Title','Text'],['Word','First. Second!'],['章','新しい 🐦'],['العربية','سؤال']])]),
  make('key',explicit,[table([['Name','Code'],['Short','`alpha`'],['Long','Data **bold** and *italic*.']])]),
  make('striped',explicit,[a],{tableStyle:{rules:'booktabs',bodyAlternateBackgroundEnabled:true,bodyAlternateBackground:{hex:'#E2F8EE',model:'hex'}}}),
  make('align',explicit,[table([['Title','Number'],[{content:'A word',align:'center',verticalAlign:'middle'},{content:'1',align:'right',verticalAlign:'bottom'}]])]),
  make('picture-cell',explicit,[table([['Site','Map'],['Path',{content:'Door',image:{resourceId:'pic',width:0.6}}]]),...picture.resources]),
  make('matrix',explicit,[table([[{content:'Days',colSpan:2,rowSpan:2},{content:'',hiddenBy:{row:0,col:0}},'A'],
      [{content:'',hiddenBy:{row:0,col:0}},{content:'',hiddenBy:{row:0,col:0}},'B'],
      ['1','2','3']])]),
];
