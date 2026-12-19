// Public citation pipeline inputs from the Markdown cookbook. Capture the
// processor boundary. No recipe code runs and no reference output is edited.
import {strict as assert} from 'node:assert';
import {openSync,closeSync,writeSync,readFileSync,readdirSync} from 'node:fs';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
const require=createRequire(new URL('../../packages/postext-cli/package.json',import.meta.url));
const p=await import(pathToFileURL(require.resolve('postext')).href);
const c=await import(pathToFileURL(require.resolve('postext-citeproc')).href);
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
const engine=c.createCiteprocEngine({styles:c.STYLES,locales:c.LOCALES});
const base=new URL('../../cookbook/',import.meta.url);
const read=file=>readFileSync(new URL(file,base),'utf8');
const specs={
  'ai-preprint-prompt-exemplars':['natbib'],
  'apa-thesis-with-bibtex':['apa'],
  'arabic-research-article':['chicago-notes-bibliography','ar'],
  'bilingual-metascience-essay':['elsevier-vancouver'],
  'clinical-paper-line-edges':['elsevier-vancouver','en-GB'],
  'clinical-trial-consort-flow':['apa'],
  'edited-volume-chapter-bibliographies':['chicago-author-date'],
  'gbt7714-chinese-paper':['china-national-standard-gb-t-7714-2015-numeric','zh-CN'],
  'history-essay-chicago-notes':['chicago-notes-bibliography'],
  'ieee-conference-paper':['ieee-collapse'],
  'journal-article-full-metadata':['apa'],
  'legal-opinion-oscola':['oscola','en-GB'],
  'medical-article-vancouver':['vancouver'],
  'ml-paper-theorems-proofs':['harvard-cite-them-right'],
  'mla-humanities-essay':['modern-language-association'],
  'one-text-four-citation-styles':['apa chicago-author-date ieee iso'],
  'outbreak-report-bulletin':['american-medical-association'],
  'physics-letter-two-columns':['aps'],
  'pmc-ready-article':['american-medical-association','en-GB'],
  'protein-paper-methods-section':['nature','en-GB'],
  'scielo-article-bilingual':['apa','en-GB'],
  'sist02-research-paper':['sist02','ja-JP'],
  'vertical-book-with-jiazhu-citations':['china-national-standard-gb-t-7714-2015-note','zh-TW'],
  'zotero-bibtex-nocite':['chicago-author-date'],
};
const ieee=c.STYLES.ieee.replace('<citation>', '<citation collapse="citation-number">');
// Reuse only the quoted partial styles, without evaluating the scripts.
const physics=read('physics-letter-two-columns/script.js');
const fragment=(start,end)=>[...physics.split(start)[1].split(end)[0].matchAll(/'([^'\n]*)'/g)].map(m=>m[1]).join('');
const article=fragment("const ARTICLE = ","const BOOK = ");
const book=fragment("const BOOK = ","const aps = ");
const aps=ieee.replace(/<layout delimiter=", ">\s*<group prefix="\[" suffix="\]" delimiter=", ">/,
  '<layout prefix="[" suffix="]" delimiter=","><group delimiter=", ">').replace('et-al-min="7"','et-al-min="11"')
  .replace(/<bibliography[\s\S]*<\/bibliography>/,'<bibliography second-field-align="flush">'
    +'<layout suffix="."><text variable="citation-number" prefix="[" suffix="]"/><text '
    +'macro="author"/><choose><if type="manuscript"><text variable="note" prefix=" "/></if>'
    +'<else><group prefix=", " delimiter=", "><choose><if type="article-journal">'+article
    +'</if><else-if type="book chapter" match="any">'+book+'</else-if><else><text variable='
    +'"URL"/><text variable="note"/></else></choose></group></else></choose></layout></bibliography>');
const custom={
  aps,'ieee-collapse':ieee,
  natbib:c.STYLES['chicago-author-date'].replace(/(<group delimiter=") (">\s*<text macro="author-inline"\/>)/g, '$1, $2'),
  vancouver:c.STYLES['elsevier-vancouver']
    .replace('<text variable="citation-number" prefix="[" suffix="]"/>','<text variable="citation-number" suffix="."/>')
    .replace('<text variable="volume"/>','<group><text variable="volume"/><text variable="issue" prefix="(" suffix=")"/></group>'),
};
const cases=[];
let current;
const inputs=new WeakMap();
p.registerCitationEngine({...engine,createProcessor(options){
  const proc=engine.createProcessor(options);
  let citations, clusters;
  const wrapper={...proc,cite(input){
    clusters=structuredClone(input);
    citations=proc.cite(input);
    return citations;
  },bibliography(ids){
    const bibliography=proc.bibliography(ids);
    const snapshot={options,clusters,ids,result:{kind:proc.kind,numeric:proc.numeric,terms:proc.terms,
      citations,bibliography,numbers:Object.fromEntries(proc.citationNumbers())}};
    inputs.set(wrapper,snapshot);
    return bibliography;
  }};
  return wrapper;
}});
for(const [folder,[styles,tag]] of Object.entries(specs)){
  for(const lang of ['en','es']){
    const all=readdirSync(new URL(folder+'/',base)).filter(f=>/^content\.(?!(?:cases|complaints|notifiable|resources|captions)\.)/.test(f));
    if(!all.includes('content.'+lang+'.md'))continue;
    const files=all.filter(f=>f.endsWith('.'+lang+'.md')||lang==='es'&&f.endsWith('.en.md')&&!all.includes(f.replace('.en.md','.es.md'))).sort();
    const script=read(folder+'/script.js');
    const order=files.map(file=>{
      const part=file.slice(8,-(lang.length+3)).replace(/\.$/,'');
      const marker=part?'/* @content:'+part+' ':'/* @content ';
      const i=script.indexOf(marker);
      return [i<0?Number.MAX_SAFE_INTEGER:i,file];
    }).sort(([a],[b])=>a-b).map(([,file])=>folder+'/'+file);
    const [ctx]=p.bookCitationContexts(order.map(file=>p.citationSourceOf(read(file))));
    if(!ctx.items.length)throw Error('Missing items in '+folder+'/'+lang);
    const locale=lang==='es'&&(!tag||['scielo-article-bilingual','pmc-ready-article','clinical-paper-line-edges'].includes(folder))?'es-ES':tag??'en-US';
    for(let id of styles.split(' ')){
      if(id==='iso')id='iso690-author-date-'+lang;
      current={name:folder+'/'+lang+'/'+id,sources:order};
      const notes=folder==='vertical-book-with-jiazhu-citations'?'warichu':'footnote';
      const citations=p.resolveCitationsConfig(custom[id]?{style:'custom',customStyle:custom[id],notes}:{style:id,notes});

      const processed=p.processCitations(ctx,{citations},locale);
      const data=inputs.get(processed?.processor);
      if(!data)throw Error('No public reference record for '+current.name);
      cases.push({...current,...data});
    }
  }
}
p.registerCitationEngine(undefined);
const fd=openSync(process.argv[2],'wx');
try{for(const row of cases)writeSync(fd,JSON.stringify(row)+'\n');}finally{closeSync(fd);}
console.log(JSON.stringify({version:p.POSTEXT_VERSION,backend:p.activeEngineKind(),recipes:Object.keys(specs).length,
  cases:cases.length,clusters:cases.reduce((n,r)=>n+r.clusters.length,0),entries:cases.reduce((n,r)=>n+r.result.bibliography.entries.length,0)}));
