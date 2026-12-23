// Public protocol queries for the same authored title and tab used by Word.
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';

const sample=JSON.parse(readFileSync(new URL('./word-tabs.json',import.meta.url),'utf8')).both;
const {config,markdown}=sample;
const field=markdown.indexOf('Plan A');
const address={page:0,fragment:1};
const label={...address,line:1};
const caret={op:'caret',chapter:0,utf16:field};
const positions={anchor:{chapter:0,utf16:field},focus:{chapter:0,utf16:field+6}};

export function calloutCases(cases,data,font,title){
  data.boxSource=markdown;
  data.boxCorrection='Carte B';
  cases.callout=[font,title,[{op:'open',config},'boxSource'],[{op:'compose'}],
    [{op:'fragment',...address}],[{op:'line',...label,glyphs:true}],[caret],
    [{op:'carets',...label}],[{op:'tabs',...label}],[{op:'readings',...label}],
    [{op:'select',selections:[positions]}],[{op:'page',page:0}],
    [{op:'edit',chapter:0,unit:'utf16',revision:0,start:field,end:field+6},'boxCorrection'],
    [{op:'fragment',...address}],[{op:'line',...label}],[caret],[{op:'line',...address,line:0}],[{op:'capabilities'}]];
  return ({callout:r})=>{
    const f=r[4], line=r[5], box=f.callout;
    assert.equal(r[3].pages,1);
    assert.deepEqual(f.lines,[]);
    assert.equal(box.title,'The coast');
    assert.equal(box.header[0].role,'generated');
    assert.equal(box.header[0].source,null);
    assert.equal(r[16].role,'calloutTitle');
    assert.equal(r[16].text,box.title);
    assert.equal(r[17].calloutFields,true);
    assert.equal(line.role,'calloutLabel');
    assert.equal(line.text,'Plan A');
    assert.deepEqual(f,r[11].fragments[1]);
    assert.equal(box.titleField.firstLine,0);
    assert.equal(box.titleField.lineCount,1);
    assert.equal(box.titleField.direct,true);
    assert.deepEqual(box.titleField.source,r[16].source);
    assert.equal(box.label.line,1);
    assert.deepEqual(box.label.source,line.source);
    // The sample leaves the 300 dpi page default in force. Its tab rises 6 pt.
    assert.equal(box.backing[1],f.bounds[1]+6*300/72);
    assert.equal(box.label.bounds[1],f.bounds[1]);
    assert.equal(line.source.start.utf16,field);
    assert.equal(line.source.start.utf8,Buffer.byteLength(markdown.slice(0,field)));
    assert.ok(line.glyphs.length>0);
    assert.equal(r[6].line,1);
    assert.equal(r[6].offset.utf16,field);
    assert.ok(r[7].length && r[7].every(c=>c.line===1 && c.offset.utf16>=field && c.offset.utf16<=field+6));
    assert.deepEqual(r[8],[]);
    assert.deepEqual(r[9],[]);
    assert.ok(r[10].length && r[10].every(h=>h.line===1 && h.fragment===1));
    assert.equal(r[12].revision,1);
    assert.deepEqual(r[13].callout.header,box.header);
    assert.deepEqual(r[13].callout.label.placed,r[14]);
    assert.equal(r[14].text,'Carte B');
    assert.equal(r[14].source.end.utf16,field+7);
    assert.equal(r[15].revision,1);
  };
}
