// Compare complete public session pages with glyph detail and all
// diagnostics before and after the bounded remeasurement change.
// This deliberately uses the publication ceiling on continuations.
import {strict as assert} from 'node:assert';
import {createHash} from 'node:crypto';
import {readFileSync,writeFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {cases as stories} from './links.mjs';
import {cases as contents} from './contents.mjs';

const require=createRequire(new URL('../../../packages/postext-cli/package.json',import.meta.url));
const {SessionLibrary}=await import(pathToFileURL(require.resolve('postext/session')));
const [binary,output,...options]=process.argv.slice(2);
if(!output)throw Error('linked-proof.mjs input.node new-output.ndjson [--baseline]');
const library=binary.endsWith('.wasm')?await SessionLibrary.fromWasm(await WebAssembly.compile(readFileSync(binary))):
  new SessionLibrary(require(resolve(binary)));
const bytes=name=>readFileSync(new URL('../../../packages/postext-cli/fonts/'+name+'.ttf',import.meta.url));
const fonts=['400','400i','700','700i'].map(s=>[bytes('EBGaramond-'+s),
  {family:'EB Garamond',weight:parseInt(s,10),italic:s.endsWith('i')}]);
const hash=v=>createHash('sha256').update(JSON.stringify(v)).digest('hex');
const px=value=>({value,unit:'px'});

function corpus(){
  const examples=stories();
  const turn=examples.find(c=>c.key==='triple-repeat');
  const short=i=>'Row '+i;
  const long=i=>short(i)+' goes past the old bridge at the mouth of the river and follows the road to the market.';
  const marked=i=>short(i)+' has *several* [linked words](https://example.org) and a **long note** here.';
  const passages=[
    ['mini',short,64],
    ['long',long,15],
    ['marked',marked,19],
    ['breaks',i=>short(i)+'  \n'+marked(i),18],
    ['list',i=>(i+1)+'. '+(i%4?short(i):long(i)),28],
    ['head',i=>i%5?long(i):'## Heading '+i,15],
    ['mixed',i=>i%2?'Río '+i+' العربية 第12回 on the far side of the water.':short(i),23],
    ['inset',i=>i%9?short(i):':::callout\nEmbedded '+i+'\n:::',28],
  ];
  const sizes=[[510,280],[280,510],[510,280,280],[280,510,280],[510,280,460],[460,460,460]];
  const result=[...examples,...contents()];
  for(const [kind,text,n] of passages){
    for(const [s,widths] of sizes.entries()){
      for(const [k,h] of [42,84,127,245].entries()){
        const doc=structuredClone(turn);
        doc.key=[kind,s,k].join('-');
        doc.markdown=['::::page{template=p}',':::frame{slot=slot0}',
          Array.from({length:n},(_,i)=>text(i)).join(kind==='list'?'\n':'\n\n'),':::','::::'].join('\n');
        const frames=doc.config.pageTemplates[0].frames;
        frames.length=widths.length;
        frames.forEach((f,i)=>{
          f.width=px(widths[i]);
          f.height=px(i===0&&k===0?20:h+(i%2)*42);
          if(i===frames.length-1){
            delete f.next;
            f.overflow={continueIn:'next-page',mark:k===3};
          }
          if(s===4&&k>0){
            f.columns=2;
            f.columnGap=px(19);
          }
        });
        if(k===2)doc.config.layout.boxChildSplitMinLines=1;
        if(s===1)doc.config.bodyText.optimalLineBreaking=false;
        if(s===2)doc.config.bodyText.firstLineIndent=px(50);
        if(s===3)doc.config.bodyText.textAlign='justify';
        if(s===0&&k===3)doc.config.layout.writingMode='vertical-rl';
        result.push(doc);
      }
    }
  }
  return result;
}

const controls=corpus();
const pins=options.includes('--baseline')?null:readFileSync(
  new URL('../baseline/composed/linked-proof.ndjson',import.meta.url),'utf8').trim().split('\n').map(l=>JSON.parse(l));
if(pins)assert.equal(controls.length,pins.length);
const records=[],differences=[];
for(const [index,v] of controls.entries()){
  const s=library.session();
  try{
    for(const [data,face] of fonts)s.registerFont(data,face);
    s.open(v.markdown,{config:v.config,locale:'en'});
    const {pages,statistics}=s.compose();
    const sheet=Array.from({length:pages},(_,i)=>s.page(i,true));
    const result={key:v.key,input:hash(v),pages,
      lines:sheet.reduce((n,p)=>n+p.fragments.reduce((a,f)=>a+f.lines.length,0),0),
      output:hash([statistics.converged,s.diagnostics(),...sheet])};
    if(pins)try{assert.deepEqual(result,pins[index]);}catch{differences.push(v.key);}
    records.push(result);
  }catch(e){console.error(v.key,e.code,e.message);throw e;}finally{s.close();}
}
writeFileSync(output,records.map(v=>JSON.stringify(v)+'\n').join(''),{flag:'wx'});
console.log(records.length,'cases',records.reduce((n,r)=>n+r.pages,0),'pages',
  records.reduce((n,r)=>n+r.lines,0),'lines',differences.length,'differences');
assert.deepEqual(differences,[]);
