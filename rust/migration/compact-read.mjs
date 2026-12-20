// Read the Rust writer's output using the public v1 API. Construct
// the independent extension on the JS side for an exact byte comparison.
import {strict as assert} from 'node:assert';
import {createHash} from 'node:crypto';
import {readFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {join} from 'node:path';
import {pathToFileURL} from 'node:url';
const require=createRequire(new URL('../../packages/postext-cli/package.json',import.meta.url));
const p=await import(pathToFileURL(require.resolve('postext')));
const backend=process.env.POSTEXT_ENGINE;
assert.ok(['native','wasm'].includes(backend));
assert.equal(p.activeEngineKind(),backend);
const dir=process.argv[2];
if(!dir)throw Error('Usage: compact-read.mjs RUST-OUTPUT-DIRECTORY');
const controls=JSON.parse(readFileSync(new URL('./baseline/compact-'+backend+'.json',import.meta.url),'utf8'));
const hash=data=>createHash('sha256').update(data).digest('hex');
const read=name=>readFileSync(join(dir,name+'.pvdt'));
for(const [id,expected] of Object.entries(controls.fixtures)){
  const bytes=read(id);
  assert.equal(hash(bytes),expected.sha256,id);
  const doc=p.decodeCompactVdt(bytes);
  assert.equal(doc.pages.length,expected.pages,id);
  assert.equal(doc.blocks.length,expected.blocks,id);
  assert.equal(hash(p.encodeCompactVdt(doc)),expected.sha256,id+' JS re-encode');
}
const raw=read('edited');
const actual=p.decodeCompactVdt(raw);
const expected={...p.decodeCompactVdt(read('edge')),_native:{
  from:'Rust 🦉',10:false,1:true,['__proto__']:null,'\ufefftitle':'\ufefftitle',absent:undefined,
  inline:new Uint8Array([1,2,128,255]),vector:[-2147483648,2147483647,-1,0,9,12],
  nested:[-0,Infinity,NaN,2.5],bounds:{x:1,y:2,width:3,height:4},
}};
assert.deepEqual(actual,expected);
assert.equal(hash(p.encodeCompactVdt(expected)),hash(raw));
console.log(JSON.stringify({backend,originals:Object.keys(controls.fixtures).length,editedBytes:raw.length,edited:hash(raw)}));
