// Seeded citations and works in every bundled style and locale, written as
// 1.x writes them (citeproc-js through postext-citeproc). One JSON record
// per line, as in csl-host.mjs, for the native csl_probe example.
//   node rust/migration/csl-cases.mjs <new file> [--seed 1] [--count 1000] [--only names,dates]
//   node rust/migration/csl-cases.mjs <new file> --from <cases.json>
// The second form reads inputs (or whole records) and writes their values.
import {openSync,closeSync,writeSync,readFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
const require=createRequire(new URL('../../packages/postext-cli/package.json',import.meta.url));
const c=await import(pathToFileURL(require.resolve('postext-citeproc')).href);
const args=process.argv.slice(2);
const flag=(name,otherwise)=>{const i=args.indexOf('--'+name);return i<0?otherwise:args[i+1];};
const engine=c.createCiteprocEngine({styles:c.STYLES,locales:c.LOCALES});
const styles=engine.styles().map(v=>v.id),locales=Object.keys(c.LOCALES);

// A small generator of its own, so that a seed gives the same cases anywhere.
let state=0;
const random=()=>{
  state=(state+0x6D2B79F5)|0;
  let t=Math.imul(state^(state>>>15),1|state);
  t=(t+Math.imul(t^(t>>>7),61|t))^t;
  return ((t^(t>>>14))>>>0)/4294967296;
};
const chance=p=>random()<p;
const below=n=>Math.floor(random()*n);
const pick=list=>list[below(list.length)];
const several=(list,least,most)=>Array.from({length:least+below(most-least+1)},()=>pick(list));

const n=(family,given,more)=>({family,...(given?{given}:{}),...more});
const western=[
  n('García','Ana'),n('García','Andrés'),n('García','Ana María'),n('López','Luis'),n('Smith','John'),n('Smith','Jane'),
  n('Smith','J. R.'),n('Doe','Jane'),n('Ng','A. Y.'),n('Tolkien','J.R.R.'),n('Ruiz-Picasso','Jean-Paul'),n("O'Neill",'Eugene'),
  n('Plato'),n('Gogh','Vincent',{'non-dropping-particle':'van'}),n('Fuente','Luis',{'non-dropping-particle':'de la'}),
  n('Beethoven','Ludwig',{'dropping-particle':'van'}),n('Humboldt','Alexander',{'dropping-particle':'von'}),
  n('King','Martin Luther',{suffix:'Jr.'}),n('Gates','Henry Louis',{suffix:'III'}),n('Díaz de León','Francisco'),
  n('Müller','Åsa'),n('Zimmermann','Karl-Heinz'),n('Brown','Tom'),n('Brown','Tim'),n('Eel','Ian'),n('Fox','Una'),
];
const bodies=[{literal:'World Health Organization'},{literal:'A & B Collective'},{literal:'Instituto Nacional de Estadística'}];
const scripts=[
  n('Иванов','Иван Петрович'),n('Петрова','Анна'),n('Παπαδόπουλος','Γιώργος'),n('Σεφέρης','Γιώργος'),n('الجاحظ','عمرو'),n('ابن خلدون'),
  n('张三'),n('李四'),n('王','小明'),n('夏目','漱石'),n('森','鷗外'),n('김','민수'),{literal:'商务印书馆编辑部'},
];
const others={literal:'others'};
const person=()=>{const r=random();return r<.76?pick(western):r<.86?pick(bodies):pick(scripts);};
const people=(most=5)=>{
  const count=chance(.45)?1:chance(.6)?2+below(2):chance(.8)?3+below(most):8+below(16);
  const out=[];
  for(let i=0;i<count*3&&out.length<count;i++){
    const one=person();
    if(!out.includes(one))out.push(one);
  }
  if(chance(.05))out.push(others);
  return out;
};
const titles=[
  'A book of salt','The first study','On water','Tipografía y lectura','Leer en pantalla: una historia','What is a page?','Stop! Look and listen',
  'The "small" things of life','“Quoted” from the start','A reading of ‘Ulysses’','The author’s last "word"','Notes on <i>Homo sapiens</i> in Europe',
  '<i>Hamlet</i> and its "ghosts"','H<sub>2</sub>O and x<sup>2</sup>','The <b>bold</b> and the <i>very <b>bold</b></i>','NASA and the DNA of mRNA','an all lower-case title',
  'Title that ends with a stop.','Who said "why?"','A title: "with a quotation"','Rock ’n’ roll in the 1960s','La ville et l’eau','Über die Farben',
  '排版学','《红楼梦》研究','こころ','Книга и шрифт','«Война и мир» сегодня','Η γραφή και ο χρόνος','البيان والتبيين','Reading & writing','C++ <templates>','The state-of-the-art in e-learning',
  "Children's books and the world's end",'<span class="nocase">iPhone</span> users of the World','1984','The de-facto and the in-between','Part 1: the beginning. Part 2: the end',
];
const odd=[
  n('Jones','John',{'dropping-particle':"d'"}),n('Aubignac','François',{'non-dropping-particle':'d’'}),n('One','Alan',{'non-dropping-particle':'al-'}),n('Mayrani','Sara',{'dropping-particle':'al-'}),
  n('Chen','Guo-ping'),n('Sartre','Jean-Paul'),{given:'Banksy'},n('Tserendorj','TSerendorjiin'),n('de Vries','Hugo'),n('"van Happel"','Eduard'),n('Doe','John',{suffix:'Jr.','comma-suffix':true}),n('Roe','J.-P.'),n('d’Arcy','Mary'),
];
const rare=['Core traits—self-esteem and control','The scientist–practitioner gap','Solutions of β-carotine','Areas in km² and 10³','<span class="nocase">pH</span> and x₂','A <span class="nodecor">v.</span> B','A “friend” of ‘mine’','\'Friend\', and enter','What now?—nothing','On the <span style="font-variant:small-caps;">small caps</span> phrase','L’«école» : une vie ?'];
const containers=['Journal of Things','Revista de Letras','Collected papers','Nature','The Annals of "Odd" Statistics','Revue d’histoire','文学评论','Вопросы языкознания','Proceedings of the 3rd Conference on Reading','<i>Isis</i> studies','IEEE Transactions on Paper'];
const numbers=['1','12','3','102','iv','XII','2–4','3-5','4, 6','4 & 6','Suppl. 2','12a','A3','n.s. 4','Special issue','5th','no. 7'];
const pages=['45-67','45–67','101-109','1','321–8','1101-1108','e1002','e45–e67','12, 15-18','xii-xv','100-105','1496–1504','S12-S19','33','42-45','71–72','3 & 5','567-568, 580','12-3','iv','1:3-1:12'];
const year=()=>pick([1998,2004,2019,2019,2020,2020,2020,2021]);
const part=()=>{
  const r=random();
  return r<.55?[year()]:r<.7?[year(),1+below(12)]:r<.95?[year(),1+below(12),1+below(28)]:[year(),13+below(4)];
};
const dates=()=>{
  const r=random();
  if(r<.68)return {'date-parts':[part()]};
  if(r<.80){
    const a=part(),b=[...a];
    const at=below(a.length);
    b[at]+=1+below(3);
    return {'date-parts':[a,b]};
  }
  if(r<.84)return {'date-parts':[[year()]],season:1+below(4)};
  if(r<.90)return {'date-parts':[[year()]],circa:true};
  if(r<.93)return {literal:pick(['in press','n.d.','Spring 2020','undated'])};
  if(r<.95)return {'date-parts':[[pick([-43,-350,79,476])]]};
  if(r<.97)return {'date-parts':[[String(year()),String(1+below(12))]]};
  return {'date-parts':[[year()],[0]]};
};
const types=['article','article-journal','article-magazine','article-newspaper','bill','book','broadcast','chapter','classic','collection','dataset','document',
  'entry','entry-dictionary','entry-encyclopedia','event','figure','graphic','hearing','interview','legal_case','legislation','manuscript','map',
  'motion_picture','musical_score','pamphlet','paper-conference','patent','performance','periodical','personal_communication','post','post-weblog',
  'regulation','report','review','review-book','software','song','speech','standard','thesis','treaty','webpage'];
const common=['article-journal','book','chapter','webpage','report','thesis','paper-conference','article-newspaper'];
const languages=['en','en-US','es','zh-CN','ja','ru','el','ar','de','fr'];
const optional=[
  ['container-title',.6,()=>pick(containers)],['collection-title',.2,()=>pick(['Studies in Reading','Biblioteca clásica'])],['collection-number',.1,()=>pick(numbers)],
  ['volume',.5,()=>pick(numbers)],['issue',.4,()=>pick(numbers)],['page',.6,()=>pick(pages)],['number',.2,()=>pick(numbers)],
  ['edition',.25,()=>pick(['2','3','1','21','Second','2nd','Revised ed.','4e éd.'])],['publisher',.6,()=>pick(['Salt Press','Trea','Oxford University Press','岩波書店','Wiley & Sons'])],
  ['publisher-place',.5,()=>pick(['Gijón','New York','London, UK','北京','Москва'])],['DOI',.35,()=>pick(['10.1000/xyz','10.1000/a<b>','https://doi.org/10.1000/abc'])],
  ['URL',.3,()=>pick(['https://example.org/guide','http://example.org/a?b=1&c=2','https://example.org/path_(1)/'])],['accessed',.25,()=>({'date-parts':[[2026,1+below(12),1+below(28)]]})],
  ['editor',.25,()=>people(3)],['translator',.12,()=>people(2)],['container-author',.05,()=>people(2)],['collection-editor',.05,()=>people(2)],
  ['genre',.15,()=>pick(['PhD thesis',"Master's thesis",'Working paper','Podcast'])],['medium',.08,()=>pick(['Video','CD','paper'])],['note',.1,()=>pick(['Unpublished','A note. With two sentences'])],
  ['original-date',.08,()=>({'date-parts':[[pick([1843,1914,1605])]]})],['event-title',.1,()=>'Congress on Paper'],['event-place',.08,()=>'Lisbon'],['event-date',.08,dates],
  ['authority',.1,()=>'Supreme Court'],['section',.1,()=>pick(['4','A','12–14'])],['number-of-pages',.08,()=>pick(['1','320'])],['number-of-volumes',.08,()=>pick(['1','4'])],
  ['chapter-number',.08,()=>pick(['3','IV'])],['version',.08,()=>pick(['2.1','Version 3'])],['archive',.06,()=>'National Archive'],['archive_location',.06,()=>'Box 4'],
  ['title-short',.12,()=>pick(['Short title','Salt','“Quoted”'])],['container-title-short',.12,()=>pick(['J. Things','Rev. Let.'])],['ISBN',.08,()=>'978-3-16-148410-0'],
  ['director',.05,()=>people(2)],['composer',.04,()=>people(2)],['interviewer',.05,()=>people(2)],['recipient',.05,()=>people(2)],['reviewed-author',.05,()=>people(2)],['reviewed-title',.05,()=>pick(titles)],
  ['language',.3,()=>pick(languages)],['status',.03,()=>'forthcoming'],['source',.04,()=>'Library catalogue'],['dimensions',.03,()=>'90 min'],['scale',.02,()=>'1:50000'],
];
const item=(id,type,most)=>{
  const out={id,type:type??(chance(.6)?pick(common):pick(types))};
  if(chance(.93))out.title=pick(titles);
  if(chance(.9))out.author=people(most);
  if(chance(.92))out.issued=dates();
  for(const [key,p,value] of optional)if(chance(p))out[key]=value();
  return out;
};
// A work with little more than what a citation needs.
const simple=(id,author,issued,title)=>({id,type:pick(common),title:title??pick(titles),author,issued:typeof issued==='number'?{'date-parts':[[issued]]}:issued,
  ...(chance(.5)?{'container-title':'Journal of Things',volume:'3',page:'1-9'}:{publisher:'Salt Press'})});

const labels=['page','chapter','section','figure','volume','note','line','paragraph','column','book','part','verse','issue','opus','sub-verbo'];
const locators=['33','2','2–4','3-5','4, 6','iv','IV','12a','1.2','33, 35–37','3:12','5 & 6','101-109','1321–1328'];
const prefixes=['see','see ','cf.','e.g.,','See also','see <i>also</i>','“so”'];
const suffixes=[', emphasis added','and passim',', see <i>also</i> the notes',' (emphasis added)','; my translation','.',', trans. Smith','?'];
const cite=(id,rate)=>{
  const out={id};
  if(chance(.35*rate)){out.locator=pick(locators);out.label=chance(.6)?'page':pick(labels);}
  if(chance(.15*rate))out.prefix=pick(prefixes);
  if(chance(.15*rate))out.suffix=pick(suffixes);
  if(chance(.1*rate))out.suppressAuthor=true;
  return out;
};
const cluster=(ids,{narrative=.2,most=4,rate=1}={})=>({mode:chance(narrative)?'narrative':'parenthetical',items:several(ids,1,chance(.5)?1:most).map(id=>cite(id,rate))});
const keys=count=>Array.from({length:count},(_,i)=>'w'+(i+1));

const kinds={
  // Every type with chance fields: the works.
  types(at){const ids=keys(4);return {items:ids.map((id,i)=>item(id,i===0?types[at%types.length]:undefined)),clusters:ids.map(id=>({mode:'parenthetical',items:[{id}]}))};},
  names(){const ids=keys(4);return {items:ids.map(id=>({...simple(id,people(7),year()),...(chance(.3)?{editor:people(4)}:{}),...(chance(.2)?{translator:people(2)}:{})})),
    clusters:[...ids.map(id=>({mode:'parenthetical',items:[{id}]})),cluster(ids,{narrative:1,rate:0}),cluster(ids,{narrative:1,most:2})]};},
  dates(){const ids=keys(4);return {items:ids.map(id=>({...simple(id,[pick(western)],dates()),...(chance(.4)?{accessed:dates(),URL:'https://example.org/guide'}:{}),...(chance(.2)?{'original-date':dates()}:{})})),
    clusters:[...ids.map(id=>({mode:chance(.3)?'narrative':'parenthetical',items:[{id}]}))]};},
  titles(){const ids=keys(4);return {items:ids.map(id=>({...simple(id,chance(.25)?undefined:[pick(western)],year(),pick(titles)),...(chance(.7)?{'container-title':pick(containers)}:{})})),
    clusters:ids.map(id=>({mode:'parenthetical',items:[{id}]}))};},
  // One work, and then others cited around it.
  clusters(){const ids=keys(5);const few=Array.from({length:3},()=>people(4));return {items:ids.map(id=>simple(id,pick(few),year())),clusters:Array.from({length:7},()=>cluster(ids))};},
  // The same names and years over and over.
  same(){const ids=keys(6);const a=several(western,1,3),b=[...a.slice(0,-1),pick(western)],d=[pick(western),pick(western),pick(western),pick(western)],e=[d[0],pick(western),pick(western),pick(western)];
    return {items:ids.map(id=>simple(id,pick([a,a,b,d,e]),pick([2020,2020,2019]))),clusters:Array.from({length:5},()=>cluster(ids,{rate:.4}))};},
  numbers(){const ids=keys(9);return {items:ids.map(id=>simple(id,[pick(western)],year())),clusters:Array.from({length:6},()=>({mode:chance(.15)?'narrative':'parenthetical',items:several(ids,1,7).map(id=>cite(id,.25))}))};},
  // Works cited again, near and far, with and without a place in them.
  again(){const ids=keys(3);let note=0;return {items:ids.map(id=>simple(id,people(3),year())),clusters:Array.from({length:9},()=>{
    const out=cluster(chance(.6)?ids.slice(0,1):ids,{narrative:.1,most:2,rate:.7});note+=chance(.75)?1:chance(.5)?0:7;return {...out,noteIndex:Math.max(1,note)};})};},
  // Captions before the first note, which have no note number, and then notes.
  captions(){const ids=keys(3);let note=0;return {items:ids.map(id=>simple(id,people(3),year())),clusters:Array.from({length:9},(_,at)=>{
    const out=cluster(chance(.6)?ids.slice(0,1):ids,{narrative:.1,most:2,rate:.5});if(at>1&&chance(.8))note+=chance(.8)?1:3;return {...out,noteIndex:note};})};},
  // Signs and forms that few works have: particles that join, dashes, raised
  // figures, given names alone, places in the places, commas around a work.
  signs(){const ids=keys(5);const names=[...odd,...several(western,2,3)],one=pick(names);
    return {items:ids.map(id=>({...simple(id,chance(.4)?[one]:several(names,1,3),year(),chance(.7)?pick(rare):undefined),...(chance(.5)?{page:pick(['1496-1504','1536-1538','1100-23','71-2','3\\-B','213, and 235','N110-N115','100-04'])}:{}),
        ...(chance(.25)?{issued:undefined}:{}),...(chance(.3)?{'container-title':'Annals of Paper',journalAbbreviation:'Ann. Pap.'}:{}),...(chance(.2)?{editor:[pick(names)],translator:[pick(names)]}:{})})),
      clusters:Array.from({length:6},()=>{const v=cluster(ids,{rate:.4});for(const w of v.items){
        if(chance(.25))w.prefix=pick([', and ','. See ','Compare. ','see. ','He said “so.” ','; ']);
        if(chance(.2))w.suffix=pick([' is a source,',' is another.',';','. And "so it goes"','!']);
        if(chance(.25)){w.locator=pick(['213, and 235','367-368, fig. 333','"gargoyle"','3\\-4','p. 4','1496-1504','12 and 14','ii-iv']);w.label=pick(['page','page','sub verbo','folio','act','timestamp']);}
      }return v;})};},
  // Works of any type with few or many of the fields, mostly without author.
  fields(){const ids=keys(6),dense=.15+random()*.6;return {items:ids.map((id,i)=>{
      const out={id,type:pick(types)};
      if(chance(.9))out.title=pick(['The title of a work','Alpha','“Alpha” beta','Ωmega']);
      for(const [key,,value] of optional)if(chance(dense))out[key]=value();
      if(chance(.2))out.author=[n('Aut'+i,'Bo')];
      if(chance(.8))out.issued=chance(.2)?{'date-parts':[[2001,3],[2002,4]]}:{'date-parts':[[2000+i]]};
      return out;}),clusters:[...ids.map(id=>({mode:'parenthetical',items:[{id,...(chance(.25)?{locator:'3',label:'page'}:{})}]})),
      ...Array.from({length:3},()=>({mode:chance(.5)?'narrative':'parenthetical',items:[{id:pick(ids)}]}))]};},
  // Names, dates and titles that stand next to each other in a list.
  order(){const ids=keys(9);const near=[n('García','Andrés'),n('García','A'),n('García'),n('Kim','J.K.'),n('Kim','J K'),n('Lee','Yo'),n('Lee-Roy','Al'),
      n('de Saussure','F'),n('Ångström','A'),n('Angstrom','B'),n('王','伟'),n("O’Hara",'P'),n('Leeds','Al')];
    const day=()=>({'date-parts':pick([[[2020]],[[2020,3]],[[2020,3,5]],[[2020],[2021]],[[2019,12]],[[-20]],[[400]]])});
    return {items:ids.map(id=>{const out={id,type:pick(common)};
      if(chance(.93))out.title=pick(['Alpha','“Alpha” beta','The Alpha','A beta','Alpha: beta','Éclair','<i>Alpha</i> beta','alpha','10 days','2 days','Ωmega','Жук']);
      if(chance(.86))out.author=several(near,1,pick([1,1,1,2,3,5]));
      if(chance(.88))out.issued=day();
      if(chance(.2))out['original-date']=day();
      if(chance(.15))out.volume=pick(['2','10','1']);
      if(chance(.15))out['container-title']=pick(['Z','B']);
      return out;}),clusters:[...ids].sort(()=>random()-.5).map(id=>({mode:'parenthetical',items:[{id}]}))};},
  all(){const ids=keys(6);return {items:ids.map(id=>item(id)),clusters:Array.from({length:7},()=>cluster(ids))};},
};
// The last ones only when they are asked for, so that a seed keeps its cases.
const wanted=(flag('only')??Object.keys(kinds).filter(k=>k!=='fields'&&k!=='order'&&k!=='captions').join()).split(',');

const out=openSync(args[0],'wx');
let cases=0,cited=0,works=0,failed=0;
function write(record){
  const {options,clusters,ids}=record;
  let result;
  try{
    const proc=engine.createProcessor(options);
    const citations=proc.cite(clusters),bibliography=proc.bibliography(ids);
    result={kind:proc.kind,numeric:proc.numeric,terms:proc.terms,citations,bibliography,numbers:Object.fromEntries(proc.citationNumbers())};
    cited+=citations.length;works+=bibliography.entries.length;
  }catch(error){result={failed:String(error?.message??error)};failed++;}
  writeSync(out,JSON.stringify({...record,result})+'\n');
  cases++;
}
try{
  if(flag('from')){
    const stored=JSON.parse(readFileSync(flag('from'),'utf8'));
    for(const {name,options,clusters,ids} of stored.cases??stored)write({name,options,clusters,ids});
  }else{
    const seed=Number(flag('seed','1')),count=Number(flag('count','1000'));
    for(let i=0;i<count;i++){
      state=(seed*1000003+i*7919)|0;
      const kind=wanted[i%wanted.length];
      const style=pick(styles),locale=pick(locales);
      const {items,clusters}=kinds[kind](Math.floor(i/wanted.length));
      const options={style,locale,items};
      if(chance(.5))options.collapseRanges=chance(.8);
      if(chance(.1))options.unnumberedNotes=true;
      const ids=items.map(v=>v.id);
      // 1.x writes the citations before it knows the works that only the list
      // has. Most cases cite every work, so that both say the same of them.
      const rest=ids.filter(id=>!clusters.some(v=>v.items.some(w=>w.id===id)));
      if(rest.length&&i%10!==9)clusters.push({mode:'parenthetical',items:rest.map(id=>({id})),noteIndex:(clusters.at(-1).noteIndex??clusters.length)+1});
      write({name:`${kind}/${style}/${locale}/${seed}-${i}`,options,
        clusters:clusters.map((v,at)=>({...v,noteIndex:v.noteIndex??at+1})),ids:chance(.7)?ids:undefined});
    }
  }
}finally{closeSync(out);}
console.log(JSON.stringify({cases,cited,works,failed}));
