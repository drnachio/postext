// Lay composed pages out with the native program and with a session module,
// and require the same document tree from both, value for value.
//
//   node session-composed.mjs SESSION.wasm|ADDON.node DOCUMENT_TREE CASES... [--report OUT.json]
//
// DOCUMENT_TREE is the example of the engine, built with all its features.
// CASES is `composed-sample.json` (its stored trees are not read), a file of
// cases as `composed-cases.mjs` writes, or a file with one case in each line:
// `inputs.ndjson` of `composed/host.mjs` has the 61 documents with the nine
// pages of IDML files, the children's textbook and the school pages.
//
// As in `document_tree`, a file of single lines is set in every pinned face
// (POSTEXT_NAMED_FONTS), and the others in the faces of the command line.
// The two programs take the same manifest, fonts and order of fonts. The exit
// code is 1 when a tree differs or only one of them refuses a case.
import {strict as assert} from 'node:assert';
import {spawnSync} from 'node:child_process';
import {existsSync,mkdtempSync,readFileSync,rmSync,writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join,resolve} from 'node:path';
import {SessionLibrary,exportsOf,postext} from '../session-client.mjs';

const args=process.argv.slice(2);
const at=args.indexOf('--report');
const report=at<0?null:args.splice(at,2)[1];
const [module,program,...files]=args;
if(!files.length)throw Error('usage: session-composed.mjs SESSION DOCUMENT_TREE CASES... [--report OUT.json]');
const root=new URL('../../../',import.meta.url);
const read=path=>readFileSync(new URL(path,root));
const json=path=>JSON.parse(read(path));
const {decodeCompactValue}=await postext();
const library=new SessionLibrary(await exportsOf(module));
// The number that the example writes in its manifests.
const configVersion=+/CONFIG_VERSION: u64 = (\d+)/.exec(read('rust/crates/engine/src/project/mod.rs'))?.[1];
assert.ok(configVersion>0,'CONFIG_VERSION of the engine');

/** The faces of `examples/document_tree.rs`, in its order. */
function faces(published) {
  const comics=json('rust/migration/openers/comic-faces.json').map(f=>({...f,path:new URL(f.file,root)}));
  const cli=name=>new URL('packages/postext-cli/fonts/'+name,root);
  if(!published){
    const own=[['EB Garamond','EBGaramond'],['Open Sans','OpenSans']].flatMap(([family,file])=>
      [[400,false,'400'],[400,true,'400i'],[600,false,'600'],[700,false,'700'],[700,true,'700i']]
        .map(([weight,italic,name])=>({family,weight,italic,path:cli(`${file}-${name}.ttf`)})).filter(f=>existsSync(f.path)));
    return own.concat(comics.filter(f=>['Bangers','Comic Neue'].includes(f.family)));
  }
  const cache=process.env.POSTEXT_NAMED_FONTS;
  assert.ok(cache,'POSTEXT_NAMED_FONTS names the folder of the pinned faces');
  const pinned=[json('rust/migration/composed/named-faces.json').faces,
    json('rust/migration/openers/public-faces.json'),json('rust/migration/openers/recipe-faces.json')].flat();
  return pinned.map(f=>({...f,path:f.origin==='cli'?cli(f.file):join(cache,f.file)})).concat(comics);
}
function hosted(published) {
  const session=library.session();
  for(const f of faces(published))
    session.registerFont(readFileSync(f.path),{family:f.family,weight:f.weight,italic:f.italic===true||f.style==='italic'});
  return session;
}
/** The first value that differs, with its path. A field without a value is as one that is not there. */
function differs(a,b,path='') {
  if(Object.is(a,b)||a===b||(a??null)===(b??null))return null;
  if(Array.isArray(a)&&Array.isArray(b)){
    if(a.length!==b.length)return `${path}: ${a.length} items / ${b.length} items`;
    for(const [i,v] of a.entries()){const d=differs(v,b[i],`${path}/${i}`);if(d)return d;}
    return null;
  }
  if(a&&b&&typeof a==='object'&&typeof b==='object'&&!Array.isArray(a)&&!Array.isArray(b)){
    for(const k of new Set([...Object.keys(a),...Object.keys(b)])){const d=differs(a[k],b[k],`${path}/${k}`);if(d)return d;}
    return null;
  }
  return `${path}: ${JSON.stringify(a)?.slice(0,80)} / ${JSON.stringify(b)?.slice(0,80)}`;
}
const text=new TextEncoder();
/** The tree of a case in the session, which keeps its fonts for the next one. */
function composed(session,{markdown,config,resources=[],locale=config?.locale??'en'}) {
  const manifest={id:'rules',name:'Rules',version:2,locale,configVersion,chapters:[{file:'rules.md',title:'Rules'}],config,resources};
  try{
    session.openProject([['preset.json',text.encode(JSON.stringify(manifest))],['rules.md',text.encode(markdown)]]);
    session.compose();
    return {tree:decodeCompactValue(session.documentTree())};
  }catch(e){
    if(!e.code)throw e;
    return {error:`${e.code}: ${e.message}`};
  }finally{
    session.request('closeDocument');
  }
}

const work=mkdtempSync(join(tmpdir(),'postext-trees-'));
const all=[];
try{
  for(const file of files){
    const whole=readFileSync(file,'utf8');
    const published=/\.(jsonl|ndjson)$/.test(file);
    const stored=published?whole.split('\n').filter(Boolean).map(l=>JSON.parse(l)):JSON.parse(whole);
    const cases=(stored.cases??stored).map(({tree,...c})=>c);
    const input=join(work,published?'cases.jsonl':'cases.json'),output=join(work,'trees.jsonl');
    writeFileSync(input,published?cases.map(c=>JSON.stringify(c)+'\n').join(''):JSON.stringify({cases}));
    const run=spawnSync(resolve(program),[input,output],{stdio:['ignore','ignore','inherit']});
    assert.equal(run.status,0,'document_tree');
    let session=hosted(published),n=0,pages=0,equal=0,refused=0;
    // Not by the lines of `readline`: a text may have U+2028, which it takes for the end of one.
    for(const line of readFileSync(output,'utf8').split('\n').filter(Boolean)){
      const native=JSON.parse(line),one=cases[n++];
      assert.equal(native.key,one.key);
      const other=composed(session,one);
      let difference=null;
      if(native.tree&&other.tree){
        difference=differs(native.tree,other.tree);
        pages+=native.tree.pages.length;
      }else if(native.tree||other.tree)difference=`only one is refused: ${native.error??other.error}`;
      else refused++;
      if(difference)console.log(`${one.key} ${difference}`);
      else equal++;
      all.push({file:file.split('/').pop(),key:one.key,pages:native.tree?.pages.length??null,difference});
    }
    assert.equal(n,cases.length);
    session.close();
    console.log(`${file.split('/').pop()}: ${equal} of ${n} cases with the same tree, ${pages} pages`
      +(refused?`, ${refused} refused by both`:''));
  }
}finally{rmSync(work,{recursive:true,force:true});}
if(report)writeFileSync(report,JSON.stringify(all,null,1)+'\n');
process.exitCode=all.some(c=>c.difference)?1:0;
