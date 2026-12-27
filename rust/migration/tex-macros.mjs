// Maintainer tool only. Write the symbol tables of the MathJax input that
// Postext 1.x runs into one sorted text table. The native reader has its
// own code for each named method and takes the arguments from this file.
import assert from 'node:assert/strict';
import {createRequire} from 'node:module';
import {readFileSync,readdirSync,writeFileSync} from 'node:fs';
import {dirname,join} from 'node:path';
const require=createRequire(new URL('../../packages/postext/package.json',import.meta.url));
const file=name=>require.resolve('mathjax-full/'+name);
assert.equal(require(file('package.json')).version,'3.2.2');
const {AllPackages}=require(file('js/input/tex/AllPackages.js'));
const {TeX}=require(file('js/input/tex.js'));
const {MapHandler}=require(file('js/input/tex/MapHandler.js'));
const names=new Map();
const root=dirname(file('js/input/tex/base/BaseMethods.js'))+'/..';
for(const dir of readdirSync(root,{withFileTypes:true}))if(dir.isDirectory())
  for(const name of readdirSync(join(root,dir.name)))if(/(Methods|Configuration)\.js$/.test(name)){
    const all=require(join(root,dir.name,name));
    for(const table of Object.values(all))if(table&&typeof table==='object')
      for(const [k,f] of Object.entries(table))if(typeof f==='function'&&!names.has(f))names.set(f,k);
  }
const RUSSIAN=['tg','ctg','cosec','arctg','arcctg','arcsec','arccosec','sh','ch','th','cth'];
const input=new TeX({packages:AllPackages});
const rows=new Map();
const NONE='\u2400';
const cell=v=>v==null?NONE:String(v);
function add(kind,key,fields){
  const name=kind+'\t'+key;
  assert.ok(!/[\t\n]/.test(key+fields.join('')));
  if(!rows.has(name))rows.set(name,fields.map(cell).join('\t'));
}
const symbol=(tag,v)=>[tag,v.char,...Object.entries(v.attributes??{}).map(([k,x])=>k+'='+x)];
const tags={mathchar0mi:'mi',mathchar0mo:'mo',mathchar7:'m7',delimiter:'md',mathchar0miNormal:'mn',mathcharUnit:'mu'};
for(const name of RUSSIAN)add('m',name,['Macro',`\\operatorname{${name}}`]);
// Handlers are listed in the order the parser asks them.
for(const [kind,code] of [['delimiter','d'],['macro','m'],['environment','e']])
  for(const {item:map} of input.parseOptions.handlers.get(kind)._configuration){
    if(!map.map)continue;
    for(const [k,v] of map.map){
      if(v.char!==undefined){
        // A bare delimiter is a character and not a command.
        if(kind==='macro'&&map.parser.name==='delimiter'&&k[0]!=='\\')continue;
        if(kind==='macro')add(code,k.replace(/^\\(?=.)/,''),symbol(tags[map.parser.name],v));
        else add(code,k,symbol('md',v));
      }else{
        let f=names.get(v.func)||v.func.name;
        // Methods a package keeps to itself.
        if(!f)f=/^(ce|pu)$/.test(k)?'Machine':typeof v.args[0]==='number'?'xArrow':'Macro';
        if(/^(textcomp|Bussproofs)/.test(map.name))f=map.name.slice(0,4)+f;
        add(code,k,[/^(empheq|cases)-env$/.test(map.name)?'!'+f:f,...v.args]);
      }
    }
  }
const text=MapHandler.getMap('text-macros');
for(const [k,v] of text.map)add('t',k,[names.get(v.func)??v.func.name,...v.args]);
for(const [k,v] of MapHandler.getMap('not_remap').map)add('n',k,[v.char]);
const body=[...rows].map(([k,v])=>k+'\t'+v).sort((a,b)=>{
  const x=a.split('\t',2).join('\t'),y=b.split('\t',2).join('\t');
  return Buffer.compare(Buffer.from(x),Buffer.from(y));
});
const out=new URL('../crates/engine/data/tex/macros.tsv',import.meta.url);
writeFileSync(out,body.join('\n')+'\n');
console.log({rows:rows.size,bytes:body.join('\n').length});

// The rules of the chemistry reader, in the order they are tried.
const here=createRequire(file('js/input/tex/mhchem/MhchemConfiguration.js'));
const chemistry=here.resolve('mhchemparser');
const source=readFileSync(join(dirname(chemistry),'../dist/mhchemParser.js'),'utf8');
const start='function _mhchemCreateTransitions(o) {';
assert.ok(source.includes(start));
const {machines}=new Function('exports',source.replace(start,start+'return o;')+'\nreturn {machines:_mhchemParser.stateMachines};')({});
const rules=[];
for(const [name,{transitions}] of Object.entries(machines))
  for(const [patterns,states] of Object.entries(transitions))
    for(const [at,task] of Object.entries(states)){
      const actions=[].concat(task.action_).map(a=>typeof a==='string'?a:a.option===undefined?a.type_:a.type_+'\u241f'+a.option);
      const flags=(task.revisit?'r':'')+(task.toContinue?'c':'');
      const row=[name,patterns,at,task.nextState??'',flags,...actions];
      assert.ok(row.every(c=>!/[\t\n]/.test(c)));
      rules.push(row.join('\t'));
    }
writeFileSync(new URL('chemistry.tsv',out),rules.join('\n')+'\n');
console.log({rules:rules.length,bytes:rules.join('\n').length});
