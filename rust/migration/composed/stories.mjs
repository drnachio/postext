// Load the original implementation before bundling hides private helpers.
// Attach a source index so copied and reordered blocks retain identity.
import assert from 'node:assert/strict';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
import {join} from 'node:path';
import {readFileSync} from 'node:fs';
const require=createRequire(new URL('../../../packages/postext-cli/package.json',import.meta.url));
const p=await import(pathToFileURL(require.resolve('postext')));
const {chapterParseOptions}=await import(pathToFileURL(require.resolve('postext/bundle')));
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
const load=name=>import(pathToFileURL(join(process.argv[4],'composed',name+'.js')));
const {wrapComposedPages}=await load('wrap');
const {expandRepeats,pageRepeats}=await load('repeat');
const {pageModuleUses}=await load('document');
const read=file=>readFileSync(file,'utf8').trim().split('\n').map(s=>JSON.parse(s));
const input=read(join(process.argv[2],'inputs.ndjson'));
input.push(...read(process.argv[3]).filter(x=>x.config));
const n=input.length;
const page=(content,template='p',attrs='')=>'::::page{template="'+template+'" '+attrs+'}\n'+content+'\n::::';
const box=(slot,content,attrs='')=>':::frame{slot="'+slot+'" '+attrs+'}\n'+content+'\n:::';
const pair=box('a','Start.\n\n'+box('b','Caption.')+'\n\nEnd.','title="Special"');
const grid={name:'g',kind:'grid',columns:2,repeat:{frames:['a','b'],max:2}};
const config={frameLooks:[{id:'Panel'}],pageTemplates:[
  {id:'p',frames:[{name:'a',next:'b',flow:true},{name:'b'},{name:'title',takes:'h1'},{name:'side',optional:true,style:'panel'}],
    variants:{recto:{frames:[{name:'extra'}]}}},
  {id:'split',frames:[{name:'a',flow:true,overflow:{continueIn:'#b'}},{name:'b'}]},
  {id:'send',frames:[{name:'a',next:'b',flow:true},{name:'b',overflow:{continueIn:'page:{attr.destination}#side'}}]},
  {id:'grid',frames:[{name:'a',next:'b',growWith:['b']},{name:'b',placement:{anchor:{to:'#a'}}},{name:'left',flow:true}],groups:[grid]},
  {id:'tile',role:'module',frames:[{name:'a'},{name:'b'}],groups:[grid]},
  {id:'panel',groups:[{name:'set',modules:true}]},
  {id:'empty',frames:[]},
]};
for(const [key,markdown] of [
  ['paired',page(pair+'\n\n'+pair+'\n\n'+pair,'grid')],
  ['grid-module',page(':::module{template="tile"}\n'+pair+'\n\n'+pair+'\n:::','panel')],
  ['jump',page('To next.','send','destination="later"')+'\n\n'+page('Later.','p','id="later"')],
  ['jump-back',page('Before.','p','id="before"')+'\n\n'+page('After.','send','destination="before"')],
  ['order',page(box('b','After.')+'\n\n# Title\n\nFirst.\n\n'+box('a','Second.'))],
  ['split',page(box('b','End.')+'\n\n'+box('a','Start.'),'split')],
  ['extra',page(box('extra','Side.')+'\n\n'+box('side','','look="Pane"'))],
  ['loose',page(box('unknown','Question.')+'\n\nNo slot.','empty')],
  ['unknown-instance',page(':::module{template="empty"}\nA.\n:::','panel')],
  ['code',page('~~~rs {slot="side"}\nlet x = 1;\n~~~\n\n# 🪶 {slot="title"}')],
])input.push({key:'story-'+key,markdown,config});
const bench=process.argv.includes('--bench');
for(const [i,{key,markdown,config}] of input.entries()){
  if(bench && !['school-es','idml-reference-0','/org-chart-from-modules/en/','story-paired'].some(s=>key.includes(s)))continue;
  const {content}=p.extractFrontmatter(markdown);
  const blocks=p.parseMarkdownWithIssues(content,chapterParseOptions(markdown,config)).blocks.map((b,index)=>({...b,index}));
  if(bench){
    const samples=[];
    let count;
    for(let j=0;j<106;j++){
      const before=performance.now();
      const result=wrapComposedPages(blocks,config);
      const ms=performance.now()-before;
      if(j>=5)samples.push(+ms.toFixed(6));
      count=result.blocks.filter(b=>b.containerAttrs?.__frame!==undefined).length;
    }
    console.log(JSON.stringify({key,count,samples,backend:p.activeEngineKind(),version:process.version}));
    continue;
  }
  const pages=p.composedPages(blocks);
  const warnings=p.checkComposedSlots(pages,config);
  const looks=p.checkFrameLookNames(blocks,config);
  const trace=[],stories=wrapComposedPages(blocks,config);
  let pageAt,story;
  for(const b of stories.blocks){
    if(b.composedPage){
      const design=p.resolvePageTemplate(config,b.composedPage.template,{modules:pageModuleUses(pages[b.composedPage.fenceIndex])});
      if(!design||design.role==='module')continue;
      const repeats=pageRepeats(pages[b.composedPage.fenceIndex],design);
      const cells=new Map();
      for(const row of repeats.items){
        if(!cells.has(row.group))cells.set(row.group,[]);
        cells.get(row.group).push(row.item);
      }
      pageAt={index:b.composedPage.fenceIndex,stories:[],loose:[],
        repeated:repeats.repeated.size?expandRepeats(design,cells):null};
      trace.push(pageAt);
    }else if(b.containerName==='composedPage'&&b.type==='containerEnd'){
      pageAt=undefined;
    }else if(pageAt){
      if(b.containerAttrs?.__frame!==undefined){
        story={head:b.containerAttrs.__frame,indices:[],cap:b.containerAttrs.__capHeading??null};
        pageAt.stories.push(story);
      }else if(story&&b.type==='containerEnd'&&b.containerName==='callout'&&b.index===undefined)story=undefined;
      else if(b.index!==undefined)(story?.indices??pageAt.loose).push(b.index);
    }
  }
  console.log(JSON.stringify({key,...(i>=n?{config,markdown}:{}),warnings,looks,trace}));
}
