// Shared direct-import requests for the native and WebAssembly adapters.
// The test harness owns fixture packaging. The sessions see only bytes.
import {strict as assert} from 'node:assert';
import {createRequire} from 'node:module';
import {readFileSync} from 'node:fs';
const pkg=new URL('../../../packages/postext-idml/',import.meta.url);
const {zipSync,unzipSync}=createRequire(new URL('package.json',pkg))('fflate');
const fixture=path=>readFileSync(new URL(path,pkg));
const names='reference anchored book-flow cjk-rtl links-notes magazine-pages styles tables'.split(' ');
const open={op:'open',kind:'idml'};
const members={op:'idmlMembers'};

export function addImports(data,cases,font,header){
  for(const name of names){
    const key='import-'+name;
    data[key]=fixture('src/__fixtures__/'+(name==='reference'?'':'corpus/')+name+'.idml');
    cases[key]=[font,header,[members,key],[open,key],[{op:'bundle'}],[{op:'source',chapter:0}],
      [{op:'compose'}],[{op:'page',page:0,glyphs:true}],[{op:'diagnostics'}],[{op:'review'}]];
  }
  data.sea=fixture('corpus/pictures/sea.png');
  data.lamp=fixture('corpus/pictures/lamp.png');
  data.delivery=zipSync({
    'Shop/Title.idml':data['import-book-flow'],
    'Earlier.idml':data['import-reference'],
    'Shop/Title.indd':Uint8Array.of(6,6,0xed,0xf5),
    'Shop/Links/lamp.png':data.lamp,
  },{mtime:new Date(2000,0,1)});
  cases.importDelivery=[font,header,[members,'delivery'],[{op:'file',name:'links/sea.png'},'sea'],
    [open,'delivery'],[{...open,document:'Shop/Title.idml',layout:'bad'},'delivery'],
    [{...open,document:'Shop/Title.idml',layout:'flow',name:'Luz',locale:'es',masters:false},'delivery'],
    [{op:'bundle'}],[{op:'compose'}],[{op:'page',page:0,glyphs:true}],
    [{op:'edit',chapter:2,start:0,end:0,unit:'utf8',revision:0},'word'],[{op:'bundle'}],[members,'delivery'],[{op:'summary'}]];
}

export function checkImports(results,data,decode){
  for(const name of names){
    const items=results['import-'+name];
    assert.deepEqual(items[2].documents,['']);
    assert.ok(items[3].idml.report.counts.pages>0);
    assert.ok(items[3].chapters>0);
    assert.ok(items[6].pages>0);
    const files=unzipSync(decode(items[4]));
    const preset=JSON.parse(new TextDecoder().decode(files['preset.json']));
    assert.equal(preset.chapters.length,items[3].chapters);
    assert.deepEqual(Buffer.from(files[preset.chapters[0].file]),decode(items[5]));
    if(name==='reference'){
      const {layout,report}=items[3].idml;
      assert.equal(layout,'pages');
      assert.ok(!report.findings.some(f=>f.id==='textOnPath'));
      const paths=preset.config.pageTemplates.flatMap(t=>t.frames??[]).filter(f=>f.path);
      assert.equal(paths.length,1);
      const [frame]=paths;
      assert.equal(frame.pathUnit,'pt');
      assert.match(frame.path,/^M.*C.*Z$/);
      assert.ok(frame.pathSegment.start>frame.pathSegment.end);
      assert.equal(frame.pathSegment.transform.length,6);
    }
  }
  // A real IDML import exercises both paired and grouped readings
  // outside the Markdown controls. The imported source is the chapter
  // as delivered by the session, including UTF-8 markup before the word.
  const imported=results['import-cjk-rtl'];
  const chapter=decode(imported[5]);
  const annotated=imported[7].fragments.flatMap(f=>f.lines).filter(l=>l.readings);
  assert.equal(annotated.length,1);
  const [line]=annotated;
  const source=chapter.toString('utf8');
  assert.deepEqual(line.readings.map(({text,base,source:{start,end}})=>{
    const word=source.slice(start.utf16,end.utf16);
    assert.equal(chapter.subarray(start.utf8,end.utf8).toString('utf8'),word);
    assert.equal(line.text.slice(...base),word);
    return [word,text,base,start.utf8];
  }),[['縦','たて',[0,1],144],['書','が',[1,2],167],
      ['物語','ものがたり',[4,6],193],['灯台守','とうだいもり',[15,18],263]]);
  assert.deepEqual(line.runs.flatMap(r=>r.readingIndex??[]),[0,1,2,3]);
  const picked=results.importDelivery;
  assert.deepEqual(picked[2],{documents:['Earlier.idml','Shop/Title.idml'],indd:['Shop/Title.indd'],fonts:[]});
  for(const i of [4,5])assert.equal(picked[i].failure,'configuration');
  assert.equal(picked[6].name,'Luz');
  assert.equal(picked[6].locale,'es');
  assert.deepEqual(picked[6].idml.package.links,['lamp.png']);
  assert.deepEqual(picked[6].idml.missingLinks,[]);
  assert.equal(picked[10].revision,1);
  for(const i of [7,11]){
    const files=unzipSync(decode(picked[i]));
    for(const id of ['sea','lamp'])assert.deepEqual(Buffer.from(files['resources/'+id+'.png']),data[id]);
    const preset=JSON.parse(new TextDecoder().decode(files['preset.json']));
    assert.equal(new TextDecoder().decode(files[preset.chapters[2].file]).startsWith(data.word),i===11);
  }
  assert.deepEqual(picked[2],picked[12]);
  assert.equal(picked[13].revision,1);
}

export function checkImportApi(library,data){
  const session=library.session();
  try{
    assert.equal(session.capabilities().idmlImport,true);
    assert.deepEqual(session.idmlMembers(data.delivery).documents,['Earlier.idml','Shop/Title.idml']);
    assert.throws(()=>session.openIdml(data.delivery),e=>e.code==='configuration');
    const info=session.openIdml(data.delivery,{document:'Shop/Title.idml'},[['links/sea.png',data.sea]]);
    assert.equal(info.chapters,6);
    assert.deepEqual(info.idml.missingLinks,[]);
    assert.deepEqual(info.idml.package.links,['lamp.png']);
  }finally{session.close()}
}
