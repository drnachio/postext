// Recompose the chapters independently as Markdown, including both
// revisions, while preserving the original archive and font witnesses.
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';
import {load,p,missing,openings} from './faces.mjs';
import {createCiteprocEngine,STYLES,LOCALES} from '../../../packages/postext-citeproc/dist/index.js';

export async function projects(sample){
  // Without its two optional engines 1.x prints a grey box for each
  // formula and the raw key of each citation, unlike a published book.
  await p.initMathEngine();
  assert(p.isMathReady(),'the chapters need a running math engine');
  p.registerCitationEngine(createCiteprocEngine({styles:STYLES,locales:LOCALES}));
  const cases=JSON.parse(readFileSync(new URL('../results/heading-uses-isolated.json',import.meta.url),'utf8'));
  const {openBundleZip,readBundle}=await load('bundle/index');
  const root=new URL('../../../',import.meta.url);
  const rows=[];
  for(const [path,[,,omissions]] of Object.entries(cases.cases)){
    if(omissions!==0)continue;
    assert(/^[^/]+\/.*\.postext$/.test(path)&&!path.split('/').includes('..'),path);
    const zip=openBundleZip(readFileSync(new URL(path,root)));
    const {config,resources=[],chapters}=await readBundle(zip.manifest,zip.readFile);
    // readBundle synthesizes these timestamps. They have no editorial role.
    const catalog=resources.map(({createdAt,updatedAt,...r})=>r);
    for(const [i,{markdown}]of chapters.entries()){
      const key=path+'#'+i;
      missing.clear();
      const doc=p.buildDocument({markdown,resources:catalog},config);
      const entries=[...openings(doc)].filter(e=>e.advanced&&!doc.pages[e.page].composed);
      if(!entries.length){console.warn('no ordinary designed heading',key);continue}
      const {block}=entries[0];
      const raw=markdown.slice(block.sourceStart,block.sourceEnd);
      const pos=raw.match(/^\s*#{1,6}[\t ]+/)?.[0].length;
      if(pos===undefined){console.warn('non-ATX heading',key,raw.slice(0,40));continue}
      assert.deepEqual([...missing],[],key);
      rows.push({...sample({key,markdown,resources:catalog,config},block.sourceStart+pos,'2 '),inspectChapters:true});
    }
  }
  return rows;
}
