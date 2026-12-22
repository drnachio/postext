// Compare the optional retained projection with two unmodified 1.x captures.
// Read back both revisions. Only the query and its binding conversions are timed.
import {strict as assert} from 'node:assert';
import {readFileSync,writeFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {families,inlineFace} from './inline-inputs.mjs';
import {quantiles} from './reflow-inputs.mjs';
import {inspectStill} from './stills-binding.mjs';

const [requests,wasm,native,binding,out,...args]=process.argv.slice(2);
if(!out)throw Error('Usage: media-sessions.mjs INPUTS WASM NODE SESSION FRESH-FILE [--legacy] [--smoke] [--literal] [--stills [--baseline]]');
const literal=args.includes('--literal'),operation=literal?'markupNotices':'mediaNotices';
const legacy=args.includes('--legacy'),smoke=args.includes('--smoke');
const stills=args.includes('--stills'),baseline=args.includes('--baseline');
assert(!baseline||stills);
assert(!stills||(!legacy&&!literal));
const require=createRequire(new URL('../../../packages/postext-cli/package.json',import.meta.url));
const {SessionLibrary}=await import(pathToFileURL(require.resolve('postext/session')));
const lib=binding.endsWith('.node')?new SessionLibrary(require(resolve(binding))):
  await SessionLibrary.fromWasm(readFileSync(binding));
const data=file=>readFileSync(file,'utf8').trim().split('\n').map(s=>JSON.parse(s));
const input=data(requests),left=data(wasm),right=data(native);
assert.equal(input.length,stills?450:literal?98:424);
assert.equal(left.length,input.length);
assert.equal(right.length,input.length);
const face=readFileSync(inlineFace);
const offset=(text,utf16)=>({utf16,utf8:Buffer.byteLength(text.slice(0,utf16))});
function expected(text,{sourceStart,sourceEnd,pageIndex,...fields}){
  return {...fields,page:pageIndex??null,source:{chapter:0,start:offset(text,sourceStart),end:offset(text,sourceEnd)}};
}

const keys=new Set(),rows=[];
const codes=new Set(literal?['unknownDirective','malformedEmbed']:['rotateIgnoredVertical','resourceMoved']);
for(const [i,row] of input.entries()){
  const {key,config,resources,markdown,changed,start,from,to}=row;
  const preset={name:'Puerto',id:'puerto',version:1,locale:'es',configVersion:29,
    config,resources,markdown:'one.md'};
  assert(!keys.has(key));
  keys.add(key);
  assert.equal(key,left[i].key);
  assert.equal(key,right[i].key);
  assert.deepEqual(left[i].controls,right[i].controls);
  const bytes=Buffer.from(markdown),end=start+Buffer.byteLength(from);
  assert.equal(bytes.subarray(start,end).toString(),from);
  assert.equal(bytes.subarray(0,start).toString()+to+bytes.subarray(end).toString(),changed);
  const s=lib.session();
  const states=[];
  try{
    assert.equal(s.capabilities()[operation]===true,!legacy);
    for(const family of families)s.registerFont(face,{family});
    s.openProject([['preset.json',Buffer.from(JSON.stringify(preset))],['one.md',bytes]]);
    s.compose();
    for(const [rev,text]of [markdown,changed].entries()){
      if(rev)s.edit({chapter:0,unit:'utf8',start,end,text:to});
      assert.equal(Buffer.from(s.source(0)).toString(),text);
      const ref=left[i].controls[rev].review.map(w=>expected(text,w));
      const read=legacy?()=>s.diagnostics():()=>s[operation](rev);
      const check=read();
      const original=s.diagnostics().filter(d=>codes.has(d.code));
      const picture=stills?inspectStill(s,left[i].controls[rev],ref,check,baseline,key+' revision '+rev):{};
      if(!legacy&&!baseline){
        assert.deepEqual(check,ref,key+' revision '+rev);
        for(const d of original)assert(ref.some(v=>v.kind===d.code&&v.page===d.page&&
          v.source.start.utf8===d.source.start.utf8&&v.source.end.utf8===d.source.end.utf8),key+' '+d.code);
        if(rev)assert.throws(()=>s[operation](0),e=>e.code==='stale-revision');
      }
      const samples=[];
      for(let j=-5;j<(smoke?2:101);j++){
        const t=performance.now();
        const actual=read();
        const dt=performance.now()-t;
        if(j>=0)samples.push(dt);
        assert.deepEqual(actual,check);
      }
      const prior=original.map(({code,source,page})=>({code,source,page}));
      states.push({...picture,ms:quantiles(samples),jsonBytes:Buffer.byteLength(JSON.stringify(check)),prior,
        expected:ref.length,reported:legacy?prior.length:check.length});
    }
  }finally{s.close();}
  rows.push({key,states});
}
writeFileSync(out,JSON.stringify({legacy,smoke,...stills?{baseline}:{},rows})+'\n',{flag:'wx'});
console.log(keys.size,'pairs,',rows.flatMap(r=>r.states).reduce((n,r)=>n+r.reported,0),'reported');
