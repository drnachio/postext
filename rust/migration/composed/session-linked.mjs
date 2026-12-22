// Compare committed edits of a threaded story with opening the final
// Markdown in a new session. Revision numbers belong to a single handle.
import {strict as assert} from 'node:assert';
import {cases as source} from './links.mjs';
import {cases as splits} from './splitwrap.mjs';

const px=value=>({value,unit:'px'});
const strip=value=>{
  if(Array.isArray(value))return value;
  const {revision,...result}=value;
  return result;
};
const rows=n=>'::::page{template=p}\n:::frame{slot=slot0}\n'+
  Array.from({length:4*n},(_,i)=>'Row '+i).join('\n\n')+'\n:::\n::::';

export function linkedEdits(cases,data,checks){
  receiverEdits(cases,data,checks);
  const copy=key=>structuredClone(source().find(v=>v.key===key+'-repeat').config);
  for(const kind of ['same','wide','narrow','triple','middle','turn','rtl',
    'vertical-rl','vertical-lr','vertical-frame','capped','mark','other-width','wrap','missing']){
    const name='linked-edit-'+kind;
    const config=copy(['same','wide','triple'].includes(kind)?kind:'narrow');
    const frames=config.pageTemplates[0].frames;
    for(const f of frames)f.height=px(84);
    if(kind==='middle')config.bodyText.textAlign='center';
    if(kind==='rtl')for(const f of frames)f.direction='rtl';
    if(kind==='turn')frames[1].rotate=9;
    if(kind==='vertical-frame'){
      for(const f of frames){
        f.writingMode='vertical-rl';
        [f.width,f.height]=[f.height,f.width];
      }
    }else if(kind.startsWith('vertical-'))config.layout.writingMode=kind;
    if(kind==='mark'){
      frames[1].overflow.mark='Continued';
      frames[1].height=px(126);
    }
    const raw=rows(kind==='capped'?20:6);
    const change=kind==='other-width'?'Please come to the market':kind==='wrap'?'Walking across the bridge':
      kind==='missing'?'Tree 🌳':'Café';
    const row=kind==='other-width'?12:14;
    const start=raw.indexOf('Row '+row+'\n');
    const updated=raw.slice(0,start)+change+raw.slice(start+3);
    const fresh=name+'-fresh';
    data[name]=raw;
    data[fresh]=updated;
    data[name+'-insert']=change;
    const open=key=>[[{op:'font',family:'EB Garamond'},'face'],[{op:'open',locale:'en',config},key],[{op:'compose'}]];
    const request={chapter:0,start,end:start+3,unit:'utf16',revision:0};
    const pages={triple:4,capped:17,wrap:7}[kind]??6;
    const read=[[{op:'diagnostics'}],[{op:'caret',chapter:0,utf8:start}],
      ...Array.from({length:pages},(_,page)=>[{op:'page',page,glyphs:true}])];
    cases[name]=[...open(name),[{op:'preview',...request},name+'-insert'],[{op:'edit',...request},name+'-insert'],...read];
    cases[fresh]=[...open(fresh),...read];
    checks.push(reference=>{
      const [, ,original,preview,edit,...changed]=reference[name];
      const [, ,target,...opened]=reference[fresh];
      assert.ok(original.pages>=4,name);
      assert.equal(edit.pages,target.pages,name);
      assert.equal(target.pages,pages,name);
      assert.equal(edit.diagnostics,target.diagnostics,name);
      assert.deepEqual(changed.map(strip),opened.map(strip),name);
      assert.ok(changed.every(r=>!r.failure),name);
      assert.equal(changed[1].offset.utf8,start,name);
      const local=!['capped','mark','other-width','wrap','missing'].includes(kind);
      assert.equal(edit.reflow,local?'paragraph':'publication',name);
      assert.equal(preview.preservesFlow,local,name);
      if(local){
        assert.equal(edit.statistics.parsedBlocks,1,name);
        assert.equal(edit.statistics.composedPages,1,name);
        assert.equal(edit.statistics.reusedPages,original.pages-1,name);
        const measures=kind==='triple'?3:kind==='same'?1:2;
        assert.equal(edit.statistics.measured,2*measures-1,name);
        assert.equal(edit.damage.length,1,name);
        assert.equal(edit.damage[0].page,changed[1].page,name);
        assert.deepEqual(edit.damage[0].block,preview.block,name);
      }
    });
  }
}

// A retained edit inside a cut paragraph must see the receiving mask
// even when the previous and next slots have the same width (#2514).
function receiverEdits(cases,data,checks){
  const keys=['end-plain','end-hard','end-first','end-rich','end-greedy','end-mirrored',
    'repeat-three','repeat-marks','template-wide','template-narrow'];
  for(const {config,key,markdown} of splits().filter(row=>keys.includes(row.key))){
    const name='receiver-'+key, fresh=name+'-fresh';
    const start=markdown.indexOf('water');
    assert.ok(start>0);
    data[name]=markdown;
    data[name+'-insert']='café';
    data[fresh]=markdown.slice(0,start)+'café'+markdown.slice(start+5);
    const open=key=>[[{op:'font',family:'EB Garamond'},'face'],[{op:'open',locale:'en',config},key],[{op:'compose'}]];
    const request={chapter:0,start,end:start+5,unit:'utf16',revision:0};
    const mirrored=key==='end-mirrored';
    const read=[[{op:'hit',page:0,x:mirrored?774:770,y:70}],
      [{op:'caret',chapter:0,utf8:Buffer.byteLength(markdown.slice(0,start))}],
      [{op:'diagnostics'}],[{op:'page',page:0,glyphs:true}]];
    // Keep the original point in the blank part of the receiver. Also
    // test the actual first run after resolving the flow edge (#2565).
    if(mirrored)read.push([{op:'caretAt',page:0,x:774,y:70}],
      [{op:'nearest',page:0,x:774,y:70}],[{op:'caretAt',page:0,x:821,y:70}],
      [{op:'hit',page:0,x:821,y:70}]);
    const pages=key.startsWith('end-')?1:2;
    if(pages>1)read.push([{op:'page',page:1,glyphs:true}]);
    cases[name]=[...open(name),[{op:'page',page:0,glyphs:true}],[{op:'preview',...request},name+'-insert'],
      [{op:'edit',...request},name+'-insert'],...read];
    cases[fresh]=[...open(fresh),...read];
    checks.push(reference=>{
      const [,,old,before,preview,edit,hit,caret,...changed]=reference[name];
      const [,,target,newHit,newCaret,...opened]=reference[fresh];
      for(const row of [...reference[name],...reference[fresh]])assert.ok(!row?.failure,name+' '+row?.message);
      assert.equal(old.pages,pages,name);
      assert.equal(edit.pages,target.pages,name);
      assert.equal(edit.pages,pages,name);
      // A simple direct link now permits prediction. The shape in
      // the receiver still needs the wider flow pass (#2576).
      if(key==='end-hard')assert.equal(preview,null,name);
      else assert.equal(preview.preservesFlow,false,name);
      if(key==='end-rich'){
        assert.equal(edit.statistics.parsedBlocks,1,name);
        assert.ok(preview.lines.some(l=>l.text.includes('café.')),name);
        const parts=changed[1].fragments.filter(f=>f.block?.[1]===preview.block[1]);
        assert.equal(parts.length,2,name);
        const linked=parts[1].lines.flatMap(l=>l.runs.filter(r=>r.href));
        assert.ok(linked.length>0&&linked.every(r=>r.href==='https://example.org'),name);
      }
      assert.equal(edit.reflow,'publication',name);
      const ink=mirrored?changed.pop():hit;
      const freshInk=mirrored?opened.pop():newHit;
      assert.deepEqual(changed.map(strip),opened.map(strip),name);
      assert.deepEqual(strip(caret),strip(newCaret),name);
      assert.equal(caret.offset.utf16,start,name);
      assert.equal(ink.target.kind,'text',name);
      assert.deepEqual(strip(ink.target.caret),strip(freshInk.target.caret),name);
      assert.deepEqual(ink.source,freshInk.source,name);
      assert.deepEqual(hit.source,newHit.source,name);
      if(mirrored){
        assert.equal(hit.target.kind,'fragment',name);
        assert.equal(newHit.target.kind,'fragment',name);
        const [,,inside,drag,printed]=changed;
        assert.equal(inside.offset.utf16,171,name);
        assert.equal(inside.line,0,name);
        assert.equal(drag.offset.utf16,193,name);
        assert.equal(drag.line,1,name);
        assert.equal(printed.offset.utf16,172,name);
        assert.deepEqual(ink.target.caret,printed,name);
        assert.equal(ink.fragment,hit.fragment,name);
        assert.ok(Math.abs(ink.bounds[0]-815.17)<1e-8,name);
        assert.ok(Math.abs(ink.bounds[0]+ink.bounds[2]-1066)<1e-8,name);
      }
      for(const sheet of [before,changed[1]]){
        const receiver=sheet.composed.frames.find(f=>f.name==='b');
        const f=sheet.fragments[receiver.fragments[0]];
        assert.ok(f.firstLine>0,name);
        assert.equal(f.lines[0].bounds[0],mirrored?768:764,name);
        for(const line of f.lines.slice(0,4)){
          const [x,,width]=line.bounds;
          if(mirrored)assert.ok(x+width<=1066.01,name);
          else assert.ok(x>=763.99,name);
        }
      }
      assert.equal(hit.fragment,changed[1].composed.frames.find(f=>f.name==='b').fragments[0],name);
      assert.equal(ink.target.caret.line,0,name);
    });
  }
}
