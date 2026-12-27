// Compare every page of the counter and forced separator controls before
// comparing hosts. Start each document from its in-memory project parts.
import {strict as assert} from 'node:assert';
import {isDeepStrictEqual} from 'node:util';

const familyNames=['Amiri','EB Garamond','Open Sans'];
const fonts=['Regular','Bold'].flatMap((suffix,i)=>
  familyNames.map(family=>[{op:'font',family,weight:i?700:400},'amiri'+suffix]));
const pages=count=>Array.from({length:count},(_,page)=>[{op:'page',page,glyphs:true}]);

export function counterCases(cases,data,fixture){
  for(const name of ['Regular','Bold']){
    data['amiri'+name]=fixture('apps/web/public/presets/alf-layla/fonts/Amiri-'+name+'.ttf');
  }
  const controls=['counters','chapter-breaks'].flatMap(group=>
    fixture('rust/migration/baseline/composed/'+group+'-wasm.ndjson').toString('utf8').trim()
      .split('\n').map(line=>({...JSON.parse(line),group})));
  assert.equal(controls.length,188);
  for(const {group,key,markdown,resources,config,observed} of controls){
    const name=group+'-'+key;
    data[name]=markdown;
    data[name+'-manifest']=JSON.stringify({id:'paper',name:'Paper',version:2,locale:'en',configVersion:29,
      chapters:[{file:'sample.md',title:'Sample'}],config,resources});
    cases[name]=[...fonts,[{op:'file',name:'sample.md'},name],[{op:'file',name:'preset.json'},name+'-manifest'],
      [{op:'open',kind:'project'}],[{op:'compose'}],...pages(observed.pages.length)];
    if(group==='chapter-breaks' && key==='heading-even-always-odd'){
      const at=markdown.indexOf('Beta');
      data.renamed='Delta';
      cases[name].push([{op:'edit',chapter:0,start:at,end:at+4,unit:'utf16',revision:0},'renamed'],...pages(5));
    }
  }
  return reference=>{
    const faults=[];
    for(const {group,key,observed} of controls){
      const name=group+'-'+key;
      const records=reference[name];
      const index=fonts.length+3;
      for(const row of records)assert.ok(!row?.failure,name+' '+row?.message);
      assert.equal(records[index].pages,observed.pages.length,name);
      const pages=records.slice(index+1,index+1+observed.pages.length);
      const headers=pages=>pages.map(p=>[p.label,p.decorations.filter(d=>d.kind==='text').map(d=>d.line.text).join('')]);
      assert.deepEqual(headers(pages),observed.pages,name);
      if(observed.blanks){
        assert.deepEqual(pages.map(p=>p.blankForForce?'force':p.blankForParity?'parity':null),observed.blanks,name);
        assert.ok(pages.every(p=>!(p.blankForForce && p.blankForParity)),name);
      }
      const stories={heading:[],paragraph:[],marker:[],list:[],note:[],caption:[]};
      const sources=[];
      for(const p of pages){
        for(const f of p.fragments){
          const role=({listItem:'list',figure:'caption'})[f.role]??f.role;
          const body=[];
          for(const l of f.lines){
            if(l.role==='marker' && role==='list')stories.marker.push([p.index,l.text]);
            else body.push(l.text);
          }
          stories[role].push([p.index,body.join('')]);
          if(role!=='caption')sources.push([role,p.index,f.source.start.utf16,f.source.end.utf16]);
        }
      }
      for(const [role,rows] of Object.entries(stories)){
        if(!isDeepStrictEqual(rows,observed[role]))
          faults.push(name+' '+role+': '+JSON.stringify(rows.slice(0,2))+' for '+JSON.stringify(observed[role].slice(0,2)));
      }
      assert.deepEqual(sources.sort(),[...observed.sources].sort(),name+' sources');
      if(group==='chapter-breaks' && key==='heading-even-always-odd'){
        const renamed=headers(records.slice(-5));
        assert.deepEqual(renamed,observed.pages.map(([label,txt])=>[label,txt.replace('Beta','Delta')]),name);
      }
    }
    if(faults.length)throw Error(faults.join('\n'));
  };
}
