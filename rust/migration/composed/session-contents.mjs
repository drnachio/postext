// Compare the optional protocol fields with the original 1.x traces.
// A physical page/fragment pair is valid only on its own revision.
import {strict as assert} from 'node:assert';
import {cases as inputs} from './contents.mjs';

export function contentsCases(cases,data,fixture,checks){
  const controls=fixture('rust/migration/baseline/composed/session-contents.ndjson')
    .toString('utf8').trim().split('\n').map(l=>JSON.parse(l));
  const corpus=inputs();
  data.contentsBold=fixture('packages/postext-cli/fonts/EBGaramond-700.ttf');
  data.contentsBoldItalic=fixture('packages/postext-cli/fonts/EBGaramond-700i.ttf');
  assert.equal(controls.length,67);
  assert.deepEqual(controls.map(c=>c.key),corpus.map(c=>c.key));
  for(const [index,{key,pages}] of controls.entries()){
    const name='contents-'+key;
    assert.ok(!Object.hasOwn(cases,name),name);
    const {markdown,config}=corpus[index];
    data[name]=markdown;
    cases[name]=[[{op:'font',family:'EB Garamond'},'face'],
      [{op:'font',family:'EB Garamond',italic:true},'frameItalic'],
      [{op:'font',family:'EB Garamond',weight:700},'contentsBold'],
      [{op:'font',family:'EB Garamond',weight:700,italic:true},'contentsBoldItalic'],
      [{op:'open',locale:'en',config},name],[{op:'compose'}],
      ...pages.map((rows,page)=>[{op:'page',page,glyphs:!!rows.length}])];
    checks.push(reference=>{
      const records=reference[name],sheets=records.slice(6);
      assert.equal(records[5].pages,pages.length,name);
      for(const [page,rows] of pages.entries()){
        const actual=sheets[page].fragments.filter(f=>f.role==='navigation');
        assert.equal(actual.length,rows.length,name);
        for(const [k,row] of rows.entries()){
          const [role,start,end,heading,target,title,number,markers,leaders,lines]=row;
          const f=actual[k],entry=f.contents;
          assert.equal(f.generated.kind,'contents',name);
          assert.deepEqual([f.source.start.utf16,f.source.end.utf16],[start,end],name);
          assert.equal(entry.destination?.page??null,target,name);
          assert.notDeepEqual(entry.target,f.block,name);
          if(entry.destination){
            const {page,fragment}=entry.destination;
            const placed=sheets[page].fragments[fragment];
            assert.deepEqual(placed.block,entry.destination.block,name);
            if(role==='entry')assert.deepEqual(placed.block,entry.target,name);
          }
          if(role==='part'){
            assert.equal(entry.level,0,name);
            assert.equal(entry.title,title,name);
            assert.equal(entry.number,number,name);
          }else{
            assert.equal(entry.source.start.utf16,heading,name);
            assert.match(markdown.slice(heading),/^#/);
            assert.ok(entry.level>0&&entry.level<=6,name);
          }
          assert.deepEqual(f.lines.filter(l=>l.role==='marker').map(l=>l.text),markers,name);
          assert.deepEqual(f.lines.filter(l=>l.role!=='marker').map(l=>[
            l.text,l.source.start.utf16,l.source.end.utf16,
          ]),lines,name);
          const decorated=f.lines.filter(l=>l.runs.some(r=>r.leader));
          assert.deepEqual(decorated.map(()=>entry.leader),leaders,name);
          for(const l of decorated)for(const r of l.runs.filter(r=>r.leader)){
            assert.equal(r.bytes[0],r.bytes[1],name);
            const glyphs=l.glyphs.slice(...r.glyphs);
            assert.ok(glyphs.length>0&&glyphs.every(g=>g[1]===g[2]),name);
          }
        }
      }
    });
  }
}

export function checkContentsApi(library,face){
  const s=library.session();
  try{
    assert.equal(s.capabilities().contentsEntries,true);
    const {config,markdown}=inputs().find(v=>v.key==='flow-later');
    s.registerFont(face,{family:'EB Garamond'});
    s.open(markdown,{config,locale:'en'});
    s.compose();
    const sheet=s.page(0,true);
    const i=sheet.fragments.findIndex(f=>f.contents?.title==='Evening');
    const f=s.fragment(0,i,true);
    assert.deepEqual(f,sheet.fragments[i]);
    assert.deepEqual(s.block(...f.contents.target).source,f.contents.source);
    const start=markdown.indexOf('Evening');
    s.edit({chapter:0,start,end:start+7,text:'Dusk'});
    assert.equal(s.fragment(0,i).contents.title,'Dusk');
    const at=markdown.indexOf('# Evening');
    s.edit({chapter:0,start:at,end:at,text:'An extra page.\n\n:::pagebreak\n\n'});
    const dest=s.fragment(0,i).contents.destination;
    assert.equal(dest.page,f.contents.destination.page+1);
    assert.deepEqual(s.fragment(dest.page,dest.fragment).block,dest.block);
  }finally{s.close();}
}
