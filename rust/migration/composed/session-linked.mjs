// Compare committed edits of a threaded story with opening the final
// Markdown in a new session. Revision numbers belong to a single handle.
import {strict as assert} from 'node:assert';
import {cases as source} from './links.mjs';

const px=value=>({value,unit:'px'});
const strip=value=>{
  if(Array.isArray(value))return value;
  const {revision,...result}=value;
  return result;
};
const rows=n=>'::::page{template=p}\n:::frame{slot=slot0}\n'+
  Array.from({length:4*n},(_,i)=>'Row '+i).join('\n\n')+'\n:::\n::::';

export function linkedEdits(cases,data,checks){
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
