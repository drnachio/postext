// Read the first-page header of each Word section in the design_roles
// integration control. Include a chapter with a later level-one heading.
import assert from 'node:assert/strict';
import {writeFileSync,mkdirSync} from 'node:fs';
import {join} from 'node:path';
import {load,p} from './faces.mjs';
const {semanticDocx}=await load('word/index');
const host=process.env.POSTEXT_ENGINE;
assert.equal(p.activeEngineKind(),host);
const dir=process.argv[2];
mkdirSync(dir);
const mark=(text,pages)=>({kind:'text',id:text,content:text,pages,fontFamily:'Lora',
  placement:{anchor:{to:'page',edge:'top-left'}}});
const chapters=['Before.\n\n# Later','# Second','## Standalone {style=local}',
  ':::part{title="Islands"}\n:::\n\nText.','## Small'].map((markdown,i)=>({
    id:['one','two','three','four','five'][i]+'.md',title:'',markdown,
  }));
for(const legacy of [false,true])for(const override of [false,true]){
  const levels=[{level:2,span:'column',breakBefore:{enabled:false}}];
  if(override)levels.unshift({level:1,span:'page',breakBefore:{enabled:false}});
  const elements=[mark('General','body'),mark('Opening','opener'),mark('Division','part')];
  if(legacy){
    elements[0].hideOnFirstPage=true;
    elements[1].hideOnFirstPage=true;
    elements.push(mark('Start','body'));
  }
  const config={layout:{layoutType:'single'},header:{elements},footer:{elements:[]},
    headings:{levels},headingStyles:[{id:'local',span:'page',numbered:false}]};
  const exportId=(legacy?'legacy':'modern')+'-'+(override?'continuous':'default');
  const bytes=await semanticDocx({title:'Reader',chapters,config,design:'book',exportId,date:'2026-01-02T00:00:00Z'});
  writeFileSync(join(dir,exportId+'.docx'),bytes,{flag:'wx'});
}
