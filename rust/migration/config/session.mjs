// The baseline comes from the pre-migration public checker. Compare both
// the typed view and the actual display strings before and after an edit.
import {strict as assert} from 'node:assert';

const expected = rows => rows.map(([path,key,suggestion])=>({path,key,suggestion}));
const keys = findings => findings.filter(w=>w.code==='unknownConfigKey');

export function keyCases(cases,data,fixture) {
  const inputs=['keys','styles'].flatMap(group=>fixture('rust/migration/baseline/config/'+group+'.ndjson')
    .toString('utf8').trim().split('\n').map(line=>JSON.parse(line)));
  data.keySample='Sample.';
  data.keyEdit='s';
  const query={op:'unknownConfigKeys',revision:0};
  for(const {name,config} of inputs) {
    cases['keys-'+name]=[
      [{op:'unknownConfigKeys',config}],[{op:'font',family:'EB Garamond'},'face'],[{op:'open',config},'keySample'],
      [query],[{op:'compose'}],[{op:'diagnostics'}],[{op:'preflight',includeContent:true}],
      [{op:'edit',start:0,end:1,chapter:0,unit:'utf8',revision:0},'keyEdit'],[query],
      [{...query,revision:1}],[{op:'diagnostics'}],
    ];
  }
  return output=>{
    for(const {name,fields,messages} of inputs){
      const records=output['keys-'+name];
      const details=expected(fields);
      for(const i of [0,3,9])assert.deepEqual(records[i],details,name);
      for(const list of [records[5],records[6].content,records[10]]){
        const issues=keys(list);
        assert.deepEqual(issues.map(w=>w.message),messages,name);
        assert.ok(issues.every(w=>w.severity==='warning'&&w.source===null&&w.page===null),name);
      }
      assert.equal(records[8].failure,'stale-revision',name);
    }
  };
}

export function checkKeyApi(library,face){
  const s=library.session();
  try{
    assert.equal(s.capabilities().unknownConfigKeys,true);
    const config={bodyText:{fontSzie:12}};
    const issue=[{path:'bodyText.fontSzie',key:'fontSzie',suggestion:'fontSize'}];
    assert.deepEqual(s.unknownConfigKeys(config),issue);
    assert.throws(()=>s.unknownConfigKeys(),e=>e.code==='configuration');
    s.registerFont(face,{family:'EB Garamond'});
    s.open('Text.',{config});
    assert.deepEqual(s.unknownConfigKeys(),issue);
    assert.deepEqual(s.unknownConfigKeys({}),[]);
    assert.equal(s.compose().diagnostics,1);
    s.edit({chapter:0,start:0,end:1,text:'t'});
    assert.deepEqual(s.unknownConfigKeys(),issue);
    assert.equal(s.diagnostic(0).code,'unknownConfigKey');
    assert.equal(s.diagnostic(0).line,null);
  }finally{s.close();}
}
