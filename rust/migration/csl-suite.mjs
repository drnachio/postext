// Reads a copy of the public CSL test suite and writes its cases as records
// for the native csl_probe example, with the values of 1.x and the result
// that the suite expects. The suite itself is not kept in this repository.
//   node rust/migration/csl-suite.mjs <processor-tests/humans> <new file>
//   python3 rust/migration/csl-compare.py suite <file> <native file>
import {openSync,closeSync,writeSync,readFileSync,readdirSync} from 'node:fs';
import {createRequire} from 'node:module';
import {join} from 'node:path';
import {pathToFileURL} from 'node:url';
const require=createRequire(new URL('../../packages/postext-cli/package.json',import.meta.url));
const c=await import(pathToFileURL(require.resolve('postext-citeproc')).href);
const engine=c.createCiteprocEngine({styles:c.STYLES,locales:c.LOCALES});
const [folder,file]=process.argv.slice(2);

const section=(text,name)=>new RegExp(`>>=+ *${name} *=+>>\\r?\\n([\\s\\S]*?)\\r?\\n?<<=+ *${name} *=+<<`).exec(text)?.[1];
const skipped={};
const skip=why=>{skipped[why]=(skipped[why]??0)+1;};
const cite=v=>{
  const out={id:String(v.id)};
  for(const key of ['locator','label','prefix','suffix'])if(v[key])out[key]=String(v[key]);
  if(v['suppress-author'])out.suppressAuthor=true;
  return out;
};
// The clusters in their last order. A case gives them one by one, each with
// those before and after it at that moment.
function ordered(given){
  const by=new Map();
  let order=[];
  given.forEach(([own,before,after],at)=>{
    const id=own.citationID??`c${at}`;
    by.set(id,own);
    order=[...before.map(v=>v[0]),id,...after.map(v=>v[0])];
  });
  return order.map(id=>by.get(id));
}
const out=openSync(file,'wx');
let cases=0;
try{
  for(const name of readdirSync(folder).filter(v=>v.endsWith('.txt')).sort()){
    const text=readFileSync(join(folder,name),'utf8');
    const mode=section(text,'MODE')?.trim(),style=section(text,'CSL')?.trim(),wanted=section(text,'RESULT');
    if(mode!=='citation'&&mode!=='bibliography'){skip('another mode');continue;}
    if(!style?.includes('<style')||wanted===undefined){skip('not whole');continue;}
    const plain=style.slice(style.indexOf('<style'));
    const items=JSON.parse(section(text,'INPUT')).map(v=>({...v,id:String(v.id)}));
    const lists=JSON.parse(section(text,'CITATION-ITEMS')??'null'),given=JSON.parse(section(text,'CITATIONS')??'null');
    let groups=lists??(given?ordered(given).map(v=>v?.citationItems):[items.map(v=>({id:v.id}))]);
    if(groups.some(v=>!v||!v.every(w=>items.some(i=>i.id===String(w.id))))){skip('clusters that change');continue;}
    if(groups.flat().some(v=>v['author-only']||v.position!==undefined||v['near-note']!==undefined)){skip('a place or an author given by hand');continue;}
    const locale=/default-locale="([^"]*)"/.exec(plain.slice(0,plain.indexOf('>')))?.[1].split('-x-')[0]??'en-US';
    const clusters=groups.map((v,at)=>({mode:'parenthetical',items:v.map(cite),noteIndex:at+1}));
    const options={style:plain,locale,items};
    let result;
    try{
      const proc=engine.createProcessor(options);
      const citations=proc.cite(clusters);
      result={kind:proc.kind,numeric:proc.numeric,citations,bibliography:proc.bibliography()};
    }catch(error){result={failed:String(error?.message??error)};}
    writeSync(out,JSON.stringify({name:`${mode}/${name.slice(0,-4)}`,options,clusters,expected:wanted,result})+'\n');
    cases++;
  }
}finally{closeSync(out);}
console.log(JSON.stringify({cases,skipped}));
