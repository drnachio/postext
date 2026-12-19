// Independent public CSL control. Compare raw HTML, including nondiscretionary
// spaces, punctuation, periods, script, markup, ordering and per-entry labels.
import {strict as assert} from 'node:assert';
import {openSync,closeSync,writeSync,readFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
const require=createRequire(new URL('../../packages/postext-cli/package.json',import.meta.url));
const p=await import(pathToFileURL(require.resolve('postext')).href);
const c=await import(pathToFileURL(require.resolve('postext-citeproc')).href);
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
const start=performance.now();
const engine=c.createCiteprocEngine({styles:c.STYLES,locales:c.LOCALES});
const styles=engine.styles().map(v=>v.id),locales=Object.keys(c.LOCALES);
const loadedMs=performance.now()-start;
const date=y=>({'date-parts':[[y]]});
const author=(family,given)=>({family,given});
const book=(id,language,family,given,title,year,publisher,place)=>({id,type:'book',language,author:[author(family,given)],title,issued:date(year),publisher,'publisher-place':place});
const items=[
  book('garcia2020','es','García','Ana','Tipografía y lectura',2020,'Trea','Gijón'),
  {id:'lopez2019',type:'article-journal',language:'es',author:[author('López','Luis'),author('Ruiz','Eva')],
    title:'Leer en pantalla','container-title':'Revista de Letras',volume:'12',issue:'3',page:'45-67',issued:date(2019),DOI:'10.1000/xyz'},
  {id:'zhang2018',type:'book',language:'zh-CN',author:['张三','李四','王五','赵六'].map(family=>({family})),title:'排版学',
    issued:date(2018),publisher:'商务印书馆','publisher-place':'北京'},
  book('natsume','ja','夏目','漱石','こころ',1914,'岩波書店','東京'),
  {...book('jahiz','ar','الجاحظ','عمرو','البيان والتبيين',1998,'مكتبة الخانجي','القاهرة'),edition:'7'},
  book('ivan','ru','Иванов','Иван Петрович','Книга и шрифт',2017,'Пример','Москва'),
  {id:'guide',type:'webpage',language:'en',author:[{literal:'A & B Collective'}],title:'Paper & ink',
    URL:'https://example.org/guide',accessed:{'date-parts':[[2026,1,13]]}},
  {id:'essay',type:'chapter',language:'en',author:[author('Gray','Dora')],editor:[author('Simon','Alan')],title:'A close reading',
    'container-title':'Collected papers',page:'97-121',publisher:'Field Press',issued:date(2004)},
  book('garcia2','es','García','Ana','Impresión y lectura',2020,'Trea','Gijón'),
];
const input=(...ids)=>({mode:'parenthetical',items:ids.map(id=>typeof id==='string'?{id}:id)});
const narrative=(...ids)=>({...input(...ids),mode:'narrative'});
const clusters=[
  input({id:'garcia2020',locator:'33',label:'page'}),narrative('lopez2019'),
  input('zhang2018'),input('natsume'),input('jahiz'),input('ivan'),input('guide'),input('essay'),
  input('garcia2020','lopez2019','zhang2018'),input({id:'lopez2019',suppressAuthor:true,locator:'2',label:'chapter'}),
  input('garcia2'),input('absent')
].map((x,i)=>({...x,noteIndex:i+1}));
const article=readFileSync(new URL('../../packages/postext/src/jats/__fixtures__/article.md',import.meta.url),'utf8');
const research=p.parseBibtex(article.split(':::references\n')[1].split('\n:::')[0]);
const sample=[input('obanor2008','viruega2011'),input('obanor2008'),input('viruega2011')];
const control=openSync(process.argv[2],'wx');
const timings={};
let cases=0,labels=0,entries=0;
function run(name,options,clusters,bench,ids){
  const perform=()=>{
    const a=performance.now();
    const proc=engine.createProcessor(options);
    const b=performance.now();
    const citations=proc.cite(clusters);
    const d=performance.now();
    const bibliography=proc.bibliography(ids);
    const numbers=Object.fromEntries(proc.citationNumbers());
    const end=performance.now();
    return {result:{kind:proc.kind,numeric:proc.numeric,terms:proc.terms,citations,bibliography,numbers},
      times:[b-a,d-b,end-d,end-a].map(n=>+n.toFixed(6))};
  };
  const {result}=perform();
  writeSync(control,JSON.stringify({name,options,clusters,ids,result})+'\n');
  cases++;labels+=result.citations.length;entries+=result.bibliography.entries.length;
  if(bench){
    const times=[];
    for(let i=0;i<101;i++){
      const v=perform();
      assert.deepEqual(v.result,result);
      times.push(v.times);
    }
    timings[name]=times;
  }
}
try {
  run('article',{style:'apa',locale:'en-US',items:research},sample,true);
  for(const style of styles)for(const locale of locales){
    const id=style+'/'+locale;
    run(id,{style,locale,items},clusters,['apa/es-ES','ieee/en-US','chicago-notes-bibliography/en-US','china-national-standard-gb-t-7714-2015-numeric/zh-CN','sist02/ja-JP'].includes(id));
  }
  for(const style of styles){
    const numbered={style,locale:'es',items,collapseRanges:true};
    run(style+'/first',{...numbered,unnumberedNotes:true},[input('garcia2020','lopez2019','zhang2018'),input('lopez2019')],false,['ivan','lopez2019','garcia2020']);
    run(style+'/rich',{...numbered,locale:'en-GB',collapseRanges:false},[
        narrative({id:'garcia2020',suffix:', <i>see also</i>'}),input({id:'lopez2019',prefix:'see ',locator:'3-4'}),
        input('garcia2020','lopez2019','zhang2018')
    ],false);
  }
  const template='<style xmlns="http://purl.org/net/xbiblio/csl" version="1.0" class="in-text"><info><title>Probe</title><id>https://example.org/probe</id><updated>2026-01-01T00:00:00Z</updated></info><citation><layout delimiter=" · " prefix="[" suffix="]"><text variable="title" font-style="italic"/></layout></citation><bibliography><layout><text variable="title"/></layout></bibliography></style>';
  run('custom',{style:template,locale:'ar',items},[input('garcia2020','essay'),input('guide')],false);
}finally{closeSync(control);}
console.log(JSON.stringify({version:p.POSTEXT_VERSION,backend:p.activeEngineKind(),node:process.version,styles,locales,
  loadedMs,cases,labels,entries,columns:['create','cite','bibliography','total'],timings,peakKiB:process.resourceUsage().maxRSS}));
