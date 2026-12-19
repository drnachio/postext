// Form-number and field syntax controls. Keep the public host outside
// the process used to replay the same cases in Rust.
import assert from 'node:assert/strict';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
import {readFileSync} from 'node:fs';
const require=createRequire(new URL('../../packages/postext-cli/package.json',import.meta.url));
const p=await import(pathToFileURL(require.resolve('postext')).href);
const shaping=await import(pathToFileURL(require.resolve('postext/shaping')).href);
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
const bytes=new Uint8Array(readFileSync(new URL('../../apps/web/public/fonts/Lora-Regular.ttf',import.meta.url)));
const missing=new Set();
await shaping.measureWithFontFiles({onUnmeasuredFont:f=>missing.add(f)});
for(const family of ['Lora','EB Garamond','Open Sans']){
  for(const weight of [400,600,700])for(const style of ['normal','italic'])
    shaping.noteMeasuredFace(family,weight,style,bytes);
}
const numbers=[];
for(const [lang,overrides] of [
  ['en-us',{}], ['fr',{}], ['es-ES',{currencyBefore:false}], ['de-DE',{separatorStyle:1}],
  ['ja',{currency:'円'}], ['ar',{separatorStyle:3,currency:'ر.س.'}], ['en',{separatorStyle:0,currency:'$'}],
]) {
  const style=p.formNumberStyle(overrides,lang);
  for(const raw of ['12','1234.5','1.235,03','1,234.51','-1234.50','-0.09','0009','-0','-0.5',
                    '3.50','2.5','0,00','12,34,567.00','1 234,05','1\u00a0234.56','1.234',
                    '-.5','1..8','2,2,','+2','-','.',',','abc','','-12.345.679']) {
    for(const format of ['currency','integer','decimal','percent','']) {
      const expected=p.formatFieldNumber(raw,format,style)??null;
      console.log(JSON.stringify({lang,overrides,raw,format,expected}));
      numbers.push([style,raw,format,expected]);
    }
  }
}
const attrs=['','kind="checkbox" on="1"','kind="choice" options="Paris | Rome || Seoul"','multiline="true" readonly="false" required="true"',
  'format="currency"','format="decimal" tooltip="Salt"','kind="number" format="integer"',
  ...['sum(a,a,b)','product(a, b, -5.3)','min(1.0, sum(a,2))','avg(a, product(2,b), amount)','MAX( 1, 2 )',
      'sum(,a,,b,)','min(a, product(b, 23.5), 18)','product(sum(a,a,a),b)','sum(a,1) bad','sum()',
      'mean(a,b)','average(a,b)','sum(1e3,.2,3.,-4.20,a.b)','Sum (qty, total)', 'null'].map(calc=>'calc="'+calc+'"')];
for(const source of attrs) {
  const markdown=':chip[ ]{style="box" field="x" '+source+'}';
  const c={chipStyles:[{id:'box',minWidth:{value:40,unit:'pt'}}]};
  const f=p.buildDocument({markdown},c).blocks[0].lines[0].segments.find(s=>s.chip).chip.field;
  const {sizePx,padPx,fontString,...field}=f;
  console.log(JSON.stringify({markdown,field}));
}
assert.deepEqual([...missing],[]);
const samples=[];
for(let i=0;i<101;i++){
  const start=performance.now();
  let chars=0;
  for(const [style,raw,format] of numbers)chars+=(p.formatFieldNumber(raw,format,style)??'').length;
  samples.push(+(performance.now()-start).toFixed(6));
  assert.ok(chars>0);
}
console.error(JSON.stringify({backend:p.activeEngineKind(),version:p.POSTEXT_VERSION,numbers:numbers.length,fields:attrs.length,samples}));
