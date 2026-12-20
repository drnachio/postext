// Check slot ownership separately from the page design and final layout.
import assert from 'node:assert/strict';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
import {join} from 'node:path';
import {readFileSync} from 'node:fs';
const require=createRequire(new URL('../../../packages/postext-cli/package.json',import.meta.url));
const p=await import(pathToFileURL(require.resolve('postext')));
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
const read=name=>readFileSync(join(process.argv[2],name+'.ndjson'),'utf8').trim().split('\n').map(s=>JSON.parse(s));
const {chapterParseOptions}=await import(pathToFileURL(require.resolve('postext/bundle')));
const input=read('inputs');
const ref=read('expected');
const config={pageTemplates:[
  {id:'p',frames:[{name:'a',flow:true},{name:'b'},{name:'h',takes:'h1'},{name:'toc',takes:'toc'}]},
  {id:'i',role:'module',frames:[{name:'body',flow:true},{name:'side'}]},
  {id:'m',groups:[{name:'stack',modules:true}]},
  {id:'pair',spread:true,frames:[{name:'card'}]},
  {id:'cards',frames:[{name:'question'},{name:'answer'}],groups:[{name:'tiles',kind:'grid',repeat:{frames:['question','answer']}}]},
]};
const page=(s,id='p')=>'::::page{template="'+id+'"}\n'+s+'\n::::';
const frame=(slot,text)=>':::frame{slot="'+slot+'"}\n'+text+'\n:::';
const moduleText=(attrs,text)=>':::module{'+attrs+'}\n'+text+'\n:::';
for(const [key,markdown]of [
  ['bare','::::page\nLoose.\n::::'],
  ['unclosed','::::page{template="p"}\nUnclosed.'],
  ['next-page','::::page{template="p"}\nOpen.\n'+page('New.')],
  ['missing-end',page(':::frame{slot="a"}\nText.')],
  ['long', '::::: page {template="p"}\nA.\n::::\nB.\n:::::'],
  ['unmatched','A.\n::::\nB.'],
  ['flags','  ::::page {#page1 template="p" spread=false proof title="世界 🖐"}\r\nBody.\r\n::::'],
  ['heading-slot',page('# A heading {slot="b"}\n\n# First\n\n# Second\n\nText.')],
  ['inline-slot',page('::resource{id="art" slot="b"}\n\nA.\n\n## Name {slot="wrong"}')],
  ['toc',page('::toc\n\nText here.')],
  ['box',page(':::callout{slot="b" style="note"}\nA.\n:::\n\nText.')],
  ['inner',page(frame('a',frame('b','Inside.')+'\n\nMore.'))],
  ['empty-slot',page(frame('','No name.'))],
  ['repeat',page(frame('question','Ask.')+'\n\n'+frame('answer','Yes.')+'\n\n'+frame('question','Again?'),'cards')],
  ['pair',page(frame('card','A.'),'pair')],
  ['module-unknown',page(moduleText('template="missing"','Words.'),'m')],
  ['module-missing',page(moduleText('template="i"','Words.'))],
  ['module-as-page',page('Text.','i')],
  ['module-nested',page(moduleText('template="i"',moduleText('template="i"',frame('side','Words.'))),'m')],
  ['module-name',page(['x','x','bad.name'].map(name=>moduleText('template="i" name="'+name+'"',frame('side','Words.'))).join('\n\n'),'m')],
  ['literal','~~~md\n'+page('Example.')+'\n~~~\n\n'+page('Real.')],
])input.push({key,markdown,config});
for(const [i,{key,markdown,config}]of input.entries()){
  const {blocks,issues}=p.parseMarkdownWithIssues(markdown);
  const pages=p.composedPages(blocks);
  const parsed={pages,warnings:p.checkComposedSlots(pages,config)};
  if(ref[i])assert.equal(JSON.stringify(parsed),JSON.stringify(ref[i].parsed));
  const projection=blocks.map(b=>[b.type,b.containerName??b.directiveName??'',b.sourceStart,b.sourceEnd]);
  const {content,contentOffset}=p.extractFrontmatter(markdown);
  const manuscript=p.parseMarkdownWithIssues(content,chapterParseOptions(markdown,config));
  const bodyPages=p.composedPages(manuscript.blocks);
  const chapter={offset:contentOffset,pages:bodyPages,warnings:p.checkComposedSlots(bodyPages,config),
    blocks:manuscript.blocks.map(b=>[b.type,b.containerName??b.directiveName??'',b.sourceStart,b.sourceEnd]),
    issues:manuscript.issues.map(e=>e.kind)};
  console.log(JSON.stringify({key,...(!ref[i]?{markdown,config}:{}),blocks:projection,parsed,issues:issues.map(e=>e.kind),chapter}));
}
