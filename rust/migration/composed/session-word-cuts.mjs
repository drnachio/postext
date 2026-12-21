// Exercise the same public projection over every session transport.
import {strict as assert} from 'node:assert';

const control=fixture=>JSON.parse(fixture('rust/migration/composed/word-cost.json'));
const heavy=fixture=>fixture('packages/postext-cli/fonts/EBGaramond-700.ttf');
function cuts(lines){
  return lines.flatMap((l,i)=>l.wordDivided?[[i,l.wordDivided]]:[]);
}

export function divisionCases(cases,data,fixture,checks){
  const {markdown,config}=control(fixture);
  data.wordBold=heavy(fixture);
  data.wordArabic=fixture('packages/postext-pdf/src/__tests__/fixtures/bidi/IBMPlexSansArabic-Regular.ttf');
  const first=[{op:'font',family:'EB Garamond'},'face'];
  const second=[{op:'font',family:'EB Garamond',weight:700},'wordBold'];
  const arabic=[{op:'font',family:'Plex Arabic'},'wordArabic'];
  for(const [key,text,expected] of [
    ['syllable','CLIMATE',[[1,'syllable'],[2,'character']]],
    ['hard','letter-press',[[1,'syllable'],[3,'character']]],
    ['number','123456789012345',[]],
    ['arabic','فلسطينية',[[0,'character']]],
    ['short','AT',[]],
  ]){
    const name='word-division-'+key;
    const style=structuredClone(config);
    if(key==='arabic')style.bodyText.fontFamily='Plex Arabic';
    data[name]=markdown.replace('PDF/UA',text);
    cases[name]=[first,second,arabic,[{op:'open',locale:'en',config:style},name],
      [{op:'compose'}],[{op:'page',page:0}],[{op:'diagnostics'}],
      [{op:'preflight'}],[{op:'preflight',includeContent:true}],
      ...[0,1,2].map(index=>[{op:'diagnostic',index,revision:0}])];
    checks.push(reference=>{
      const records=reference[name];
      const [,,,,summary,page,all,press,review,...items]=records;
      const lines=page.fragments[0].lines;
      assert.deepEqual(cuts(lines),expected,name);
      if(key==='hard')assert.equal(lines[2].hardHyphen,true,name);
      if(key==='number'||key==='arabic'){
        const i=key==='number'?1:2;
        assert.equal(lines[i].wordOverflow,true,name);
        assert.equal(lines[i].numberOverflow,key==='number'?true:undefined,name);
        assert.equal(all.at(-1).code,key==='number'?'numberOverflow':'unbreakableWordOverflow',name);
      }
      assert.equal(summary.diagnostics,all.length,name);
      assert.equal(all.length,expected.length+Number(['number','arabic'].includes(key)),name);
      assert.ok(!Object.hasOwn(press,'content'),name);
      assert.deepEqual(review,{...press,content:all},name);
      for(const [i,d] of all.entries()){
        const {line,...rest}=items[i];
        assert.deepEqual(rest,d,name);
        assert.equal(line.page,0,name);
        assert.equal(line.fragment,0,name);
        assert.deepEqual(lines[line.line].source,d.source,name);
      }
      assert.equal(items[all.length],null,name);
    });
  }
  const name='word-findings-change';
  data[name]=markdown;
  data.wordCutChange='CLIMATE';
  const edit={chapter:0,start:7,end:13,unit:'utf16',revision:0};
  const item={op:'diagnostic',index:0,revision:0};
  const line={op:'line',page:0,fragment:0,line:1};
  cases[name]=[first,second,[{op:'open',locale:'en',config},name],[{op:'compose'}],[item],
    [line],[{op:'preview',...edit},'wordCutChange'],[item],[{op:'edit',...edit},'wordCutChange'],
    [{...item,revision:1}],[{...line,revision:1,glyphs:true}],[{op:'preflight',includeContent:true}]];
  checks.push(reference=>{
    const [,,,,before,l,trial,same,update,after,placed,report]=reference[name];
    assert.equal(before.severity,'warning');
    assert.equal(l.wordDivided,'character');
    assert.deepEqual(cuts(trial.lines),[[1,'syllable'],[2,'character']]);
    assert.deepEqual(same,before);
    assert.equal(update.reflow,'paragraph');
    assert.equal(update.diagnostics,2);
    assert.equal(after.severity,'info');
    assert.equal(placed.wordDivided,'syllable');
    assert.deepEqual(placed.source,after.source);
    assert.deepEqual(report.content.map(d=>d.code),['wordDividedBySyllable','wordDividedByCharacter']);
  });
}

export function checkDivisionApi(library,fixture){
  const s=library.session();
  try{
    assert.equal(s.capabilities().wordDivisions,true);
    s.registerFont(fixture('packages/postext-cli/fonts/EBGaramond-400.ttf'),{family:'EB Garamond'});
    s.registerFont(heavy(fixture),{family:'EB Garamond',weight:700});
    const {markdown,config}=control(fixture);
    s.open(markdown,{config,locale:'en'});
    assert.equal(s.compose().diagnostics,1);
    assert.deepEqual(s.diagnostic(0).line,{page:0,fragment:0,line:1});
    assert.equal(s.capabilities().caretAt,true);
    const mark=s.line(0,0,1);
    const [x,y]=mark.origin;
    assert.equal(s.caretAt(0,x+1,y+1).offset.utf16,7);
    assert.equal(s.caretAt(0,0,0),null);
    s.edit({chapter:0,start:7,end:13,text:'CLIMATE'});
    assert.throws(()=>s.caretAt(0,x+1,y+1,0),e=>e.code==='stale-revision');
    assert.throws(()=>s.diagnostic(0,0),e=>e.code==='stale-revision');
    assert.equal(s.diagnostic(1).severity,'warning');
    assert.equal(s.diagnostic(2),null);
    assert.deepEqual(s.preflight({includeContent:true}),{...s.preflight(),content:s.diagnostics()});
  }finally{s.close();}
}
