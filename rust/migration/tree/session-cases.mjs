// The document tree of a session on every host, and what the JavaScript
// PVDT codec reads in it. Nothing here is stored: each tree is composed in
// this run.
import {strict as assert} from 'node:assert';
import {postext,shaping} from '../session-client.mjs';

const {decodeCompactValue,encodeCompactVdt,nativeDocument,renderToHtml,NativeLayout}=await postext();
const fonts=await shaping();
const three=['One page.','Another page.','The last page.'].map(t=>(t+' ').repeat(40).trim()).join('\n\n:::pagebreak\n\n');
const second='A second document.';
const config={layout:{layoutType:'single'},header:{elements:[]},footer:{elements:[]},bodyText:{hyphenation:{enabled:false}}};
// Groups with their own kind of content, for one tree each.
const KINDS=['cascade','tasks','across','sample','tableObjects','equations','book','project','press','idmlMath'];

const bytes=reply=>Uint8Array.from(Buffer.from(reply.base64,'base64'));
function words(value,out=[]) {
  if(Array.isArray(value))value.forEach(v=>words(v,out));
  else if(value&&typeof value==='object'){
    if(Array.isArray(value.lines))out.push(...value.lines.map(l=>l.text));
    else Object.values(value).forEach(v=>words(v,out));
  }
  return out;
}

export function treeCases(cases,data,font) {
  const edit=(revision,start,end)=>({op:'edit',chapter:0,unit:'utf16',revision,start,end});
  const tree={op:'documentTree'},changes={op:'treeChanges'};
  data.treeText=three;
  data.treeSecond=second;
  data.treeSame='leaf';
  data.treeLonger='sheets';
  data.treeBlock='\n\nA new paragraph.\n\n';
  const end=three.indexOf('\n\n');
  cases.trees=[font,[{op:'open',config},'treeText'],[tree],[{op:'compose'}],
    [{...tree,revision:0}],...[0,1,2].map(page=>[{op:'pageTree',page,revision:0}]),[{op:'pageTree',page:3}],
    [{...tree,revision:3}],[changes],
    // The reader has revision 0. An edit of the same length moves nothing.
    [edit(0,4,8),'treeSame'],[{...changes,since:0,revision:1}],[{...tree,revision:1}],[{...changes,since:0}],
    // Two edits, one reading.
    [edit(1,4,8),'treeLonger'],[edit(2,4,10),'treeSame'],[{...changes,since:1,revision:3}],
    // Another number of blocks is a whole tree.
    [edit(3,end,end),'treeBlock'],[{...changes,since:3,revision:4}],[tree],
    [{...changes,since:1,revision:1}]];
  cases.treeClose=[font,[{op:'openCompact'},'archive'],[{op:'open',config},'treeText'],[{op:'compose'}],[changes],
    [{op:'open',config},'treeSecond'],[{op:'closeDocument'}],[{op:'compose'}],[tree],[changes],
    [{op:'compactInfo',archive:1}],[{op:'closeDocument'}],
    [{op:'open',config},'treeSecond'],[{op:'compose'}],[{...changes,since:0,revision:0}],[tree],
    [edit(0,2,8),'treeSame'],[{...changes,since:0,revision:1}],[{op:'closeDocument'}],
    [{op:'open',config},'treeText'],[{op:'compose'}],[tree]];
  const composed=Object.entries(cases).filter(([key,requests])=>!key.startsWith('tree')&&requests.some(([c])=>c.op==='compose'));
  const sample=composed.filter(([key],i)=>KINDS.includes(key)||i%12===0);
  const taken=sample.map(([key,requests])=>{
    const start=requests.slice(0,requests.findIndex(([c])=>c.op==='compose')).filter(([c])=>c.op!=='export'&&c.op!=='exportDiagnostics');
    const cut=start.length+1;
    cases['tree-'+key]=[...start,[{op:'compose'}],[tree],[{op:'pageTree',page:0}],[{op:'page',page:0}]];
    return ['tree-'+key,cut];
  });
  return reference=>{
    const r=reference.trees;
    const whole=decodeCompactValue(bytes(r[4]));
    assert.equal(whole.pages.length,3);
    whole.pages.forEach((page,i)=>assert.deepEqual(decodeCompactValue(bytes(r[5+i])),page));
    assert.deepEqual(words(whole.pages).join(' '),three.replaceAll('\n\n:::pagebreak\n\n',' '));
    assert.deepEqual([2,8,9,21].map(i=>r[i].failure),['layout','invalid-position','stale-revision','stale-revision']);
    assert.deepEqual(r[10],r[4]);
    // The pages that an answer keeps, taken from the tree of before.
    const [first,last]=[r[12],r[17]].map(x=>decodeCompactValue(bytes(x)));
    assert.deepEqual(first.moves,[{at:8,delta:0}]);
    assert.deepEqual(first.pages.slice(1),[1,2]);
    const {moves,...merged}=first;
    merged.pages=first.pages.map(p=>typeof p==='number'?whole.pages[p]:p);
    assert.deepEqual(merged,decodeCompactValue(bytes(r[13])));
    assert.deepEqual(r[14],r[13]);
    assert.deepEqual(last.moves.map(m=>m.delta),[2,-2]);
    assert.deepEqual(last.pages.slice(1),[1,2]);
    assert.deepEqual(r[19],r[20]);
    assert.equal(decodeCompactValue(bytes(r[19])).moves,undefined);
    const c=reference.treeClose;
    assert.deepEqual([5,7,8,9].map(i=>c[i].failure),Array(4).fill('configuration'));
    assert.deepEqual([c[6],c[11],c[18]],[null,null,null]);
    assert.deepEqual(c[10],c[1]);
    // A number of before the document was closed names no tree.
    assert.deepEqual(c[14],c[15]);
    assert.deepEqual(words(decodeCompactValue(bytes(c[15])).pages),[second]);
    assert.deepEqual(c[21],c[4]);
    assert.deepEqual(c[4],r[4]);
    let blocks=0,total=0;
    for(const [key,cut] of taken){
      const items=reference[key];
      const raw=bytes(items[cut]);
      const tree=decodeCompactValue(raw);
      assert.equal(tree.pages.length,items[cut-1].pages,key);
      assert.deepEqual(decodeCompactValue(bytes(items[cut+1])),tree.pages[0],key);
      // The encoder of 1.x can write all that the decoder read.
      assert.deepEqual(decodeCompactValue(encodeCompactVdt(tree)),tree,key);
      const doc=nativeDocument(raw,{});
      assert.equal(doc.pages.length,tree.pages.length,key);
      if(items[cut+2].fragments.some(f=>f.lines.length))assert.ok(doc.blocks.length>0||words(tree.pages).length>0,key);
      blocks+=doc.blocks.length;
      total+=raw.length;
    }
    console.log('JavaScript PVDT codec:',taken.length+2,'composed books,',blocks,'blocks,',total,'bytes read');
    return new Set(['trees 2','trees 8','trees 9','trees 21','treeClose 5','treeClose 7','treeClose 8','treeClose 9']);
  };
}

/** The published clients of the tree, on one host. */
export async function checkTreeApi(library,face,title) {
  // The HTML renderer asks for the box of a font.
  await fonts.measureWithFontFiles();
  fonts.noteMeasuredFace('EB Garamond',400,'normal',face);
  const s=library.session();
  try{
    const can=s.capabilities();
    assert.ok(can.documentTree&&can.treeChanges&&can.closeDocument);
    s.registerFont(face,{family:'EB Garamond'});
    s.registerFont(title,{family:'Open Sans',weight:700});
    s.open(three,{config});
    s.compose();
    const whole=s.treeChanges();
    assert.deepEqual(whole,s.documentTree());
    assert.match(renderToHtml(nativeDocument(whole,config)).replace(/<[^>]+>/g,' '),/Another\s+page/);
    s.edit({chapter:0,start:0,end:3,text:'This'});
    assert.ok(s.treeChanges(0).length<whole.length/2);
    assert.deepEqual(decodeCompactValue(s.pageTree(2)),decodeCompactValue(s.documentTree()).pages[2]);
    s.closeDocument();
    s.open(second,{config});
    assert.equal(s.revision,0);
    assert.equal(s.compose().pages,1);
  }finally{s.close();}
  // A reader that keeps its pages has the document of one that starts anew.
  const open=()=>{const l=new NativeLayout(library);l.registerFont(face,{family:'EB Garamond',weight:400});l.registerFont(title,{family:'Open Sans',weight:700});return l;};
  const kept=open(),texts=[three,three.replace('page','sheets'),three.replace('Another page','No page'),three.replace('\n\n','\n\nMore.\n\n')];
  for(const markdown of texts){
    const fresh=open();
    const plain=doc=>JSON.parse(JSON.stringify(doc));
    assert.deepEqual(plain(kept.document({markdown},config)),plain(fresh.document({markdown},config)));
    fresh.close?.();
  }
  kept.close?.();
}
