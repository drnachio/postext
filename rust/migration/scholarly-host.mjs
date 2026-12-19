// Execute the versioned public writers over the existing fixture inputs.
import {strict as assert} from 'node:assert';
import {readFileSync,openSync,writeSync,closeSync} from 'node:fs';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
import {ARTICLE_CONFIG,ARTICLE_FILES,ARTICLE_MD,ARTICLE_RESOURCES,NUMBERED_ENGINE}
  from '../../packages/postext/src/jats/__fixtures__/article.ts';
import {BOOK_CONFIG,BOOK_CHAPTERS} from '../../packages/postext/src/jats/__fixtures__/book.ts';
const require=createRequire(new URL('../../packages/postext-cli/package.json',import.meta.url));
const load=id=>import(pathToFileURL(require.resolve(id)).href);
const p=await load('postext'),j=await load('postext/jats');
const {readBundle,openBundleZip,pickBundleMeta}=await load('postext/bundle');
const backend=p.activeEngineKind();
assert.equal(backend,process.env.POSTEXT_ENGINE);
const read=name=>readFileSync(new URL('../../'+name,import.meta.url));
const golden=name=>read('packages/postext/src/jats/__fixtures__/'+name).toString();
const src={resources:ARTICLE_RESOURCES,resourceBytes:id=>ARTICLE_FILES.get(id)};
const fixture={...src,chapters:[{id:'article.md',markdown:ARTICLE_MD}],config:ARTICLE_CONFIG};
const book={...src,chapters:BOOK_CHAPTERS,config:BOOK_CONFIG};
const path='docs/examples/open-bundle/lantern.postext';
const zip=openBundleZip(read(path));
const opened=await readBundle(zip.manifest,zip.readFile);
const files=new Map(opened.blobs.map(item=>[item.fileId,new Uint8Array(item.bytes)]));
const lamp={chapters:opened.chapters.map(({markdown,file})=>({id:file,markdown})),
  config:opened.config,resources:opened.resources,lang:opened.config.locale??opened.locale,
  title:pickBundleMeta(zip.manifest,opened.locale).name,resourceBytes:id=>files.get(id)};
const configured=process.argv.includes('--configured');
let styleIds=[];
if(configured){
  const c=await load('postext-citeproc');
  const engine=c.createCiteprocEngine({styles:c.STYLES,locales:c.LOCALES});
  styleIds=engine.styles().map(v=>v.id);
  p.registerCitationEngine(engine);
}else p.registerCitationEngine(NUMBERED_ENGINE);
const start=performance.now();
await p.initMathEngine();
const initMs=performance.now()-start;
const encode=bytes=>Buffer.from(bytes).toString('base64');
const output=openSync(process.argv[2],'wx');
const samples={};
let cases=0;
const deposit={depositor:{name:'Alice Tester',email:'alice@example.org'},registrant:'Example Field Press',
  timestamp:'20261201090000',resourceUrl:'https://example.org/article'};
async function sample(format,source,options,input,expect){
  const {citations,...settings}=options;
  if(citations)input={...input,config:{...input.config,citations}};
  const record=()=>format==='jats'?j.jatsDocument({...input,jats:settings}):j.bitsDocument({...input,bits:settings});
  const result=await record();
  if(expect&&!configured)assert.equal(result.xml,golden(expect),expect);
  const assets=result.assets.map(({path,bytes,mediaType,resourceId})=>({path,mediaType,resourceId,bytes:encode(bytes)}));
  const recordOptions=configured?{...options,citationStyle:'configured'}:options;
  const row={format,source,options:recordOptions,xml:result.xml,warnings:result.warnings,assets};
  if(expect){
    row.packages={};
    for (const kind of ['zip','pmc','meca'])row.packages[kind]=encode(j.jatsPackage(result,{name:'paper',kind}));
    if(format==='jats')row.crossref=j.crossrefDeposit(result.article,{...deposit,references:result.references,abstract:result.abstract});
  }
  writeSync(output,JSON.stringify(row)+'\n');
  cases++;
  if(!Object.keys(options).length){
    const times=[];
    for(let i=0;i<101;i++){
      const before=performance.now();
      const value=await record();
      const mid=performance.now();
      const bytes=j.jatsPackage(value,{name:'paper',kind:'meca'});
      const end=performance.now();
      assert.equal(value.xml,result.xml);
      times.push([+(mid-before).toFixed(6),+(end-mid).toFixed(6),Buffer.byteLength(value.xml),bytes.length]);
    }
    samples[format+'-'+source]=times;
  }
}
try {
  await sample('jats','article',{},fixture,'article.publishing.xml');
  await sample('bits','book',{},book,'book.bits.xml');
  for(const tagSet of ['publishing','archiving','authoring'])
    for(const version of ['1.4','1.3'])for(const math of ['mathml+tex','mathml','tex'])
      for(const references of ['both','element','mixed'])
        await sample('jats','article',{tagSet,version,math,references,assetDir:'media'},fixture);
  for(const profile of ['pmc','scielo'])await sample('jats','article',{profile},fixture);
  for(const version of ['2.2','2.1'])for(const math of ['mathml+tex','mathml','tex'])
    for(const references of ['both','element','mixed'])
      await sample('bits','book',{version,math,references,assetDir:'art'},book);
  await sample('jats','lantern',{},lamp);
  await sample('bits','lantern',{},lamp);
  if(configured){
    const matrices=[
      ...styleIds.map(style=>({style})),
      ...['style','parentheses','brackets','superscript','corner'].flatMap(marker=>
        ['en-US','ar','zh-CN'].map(locale=>({style:'ieee',marker,locale}))),
      ...['hide','text','link'].map(doi=>({style:'apa',bibliography:{doi,title:'Further reading'}})),
      {style:'apa',numbering:'chapter'},
      {style:'ieee',numbering:'chapter'},
      {style:'apa',locale:'es-ES'},
    ];
    for(const citations of matrices){
      await sample('jats','article',{citations},fixture);
      await sample('bits','book',{citations},book);
    }
  }
} finally {closeSync(output);p.registerCitationEngine(undefined);}
console.log(JSON.stringify({version:p.POSTEXT_VERSION,backend,node:process.version,cases,initMs,
  columns:['publish','meca','xmlBytes','mecaBytes'],samples,peakKiB:process.resourceUsage().maxRSS}));
