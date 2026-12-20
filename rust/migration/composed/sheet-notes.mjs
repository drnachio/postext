// Measure the existing controller and its actual note floats. A composed
// page can have notes outside the named frames, even on a one-frame design.
import { writeFileSync } from 'node:fs';
import { project } from '../notes.mjs';

const px = value => ({value,unit:'px'});
const page = (content,slot='') => '::::page{template=p}\n'+(slot?':::frame{slot='+slot+'}\n'+content+'\n:::':content)+'\n::::';
const two = page('One[^a] and two[^b].')+'\n'+page('Later[^a] and last[^c].');
const defs = '\n\n[^a]: First note.\n\n[^b]: A longer note about a place.\n\n[^c]: Another.\n';
const sample = page('A first example[^a] goes here.')+'\n\n[^a]: A short story.\n';
const config = {
  pageTemplates:[{id:'p',frames:[{name:'main',flow:true,width:px(590),height:px(700)}]}],
  layout:{layoutType:'single'},
  header:{elements:[]},footer:{elements:[]},
};
const input=(key,markdown,settings={}) => ({key,config:{...config,...settings},markdown,resources:[]});
function cases(rows){
  return [
    input('simple',sample),
    input('two-pages',two+defs),
    input('two-in-one',page('One[^a], then two[^b].')+defs),
    input('defined-first','[^a]: A short story.\n\n'+page('A first example[^a] goes here.')),
    input('inside',page('The call[^a].\n\n[^a]: Definition inside.','main')),
    input('before-and-after','Start.\n\n'+two+defs+'\n\nLast part.'),
    input('running','Normal[^a].\n\n'+page('Inside[^b].')+'\n\nAgain[^c].'+defs),
    input('no-rule',sample,{footnotes:{separator:{enabled:false}}}),
    input('custom',sample,{footnotes:{spaceAbove:px(18),spaceBelowRule:px(12),separator:{enabled:true,width:0.6,lineWidth:px(3)}}}),
    input('spread',two+defs,{footnotes:{placement:'spread'}}),
    input('end',two+defs,{footnotes:{placement:'chapterEnd'}}),
    input('different-measure',page('Cite the note[^a].')+'\n\n[^a]: '+'This is rather long. '.repeat(18),{
      pageTemplates:[{id:'p',frames:[{name:'body',flow:true,width:px(240),height:px(570)}]}]
    }),
    ...rows.filter(r=>r.markdown.includes('[^') && r.markdown.includes('::::page')),
  ];
}
function excerpt(doc) {
  const {areas,lines,blocks}=project(doc);
  const pages=doc.pages.map(p=>[p.index,!!p.composed,...['x','y','width','height'].map(k=>Math.round(p.contentArea[k]*100))]);
  return {pages,areas,blocks:blocks.filter(b=>b[2]),lines:lines.filter(l=>l[2])};
}
export function run(p,src,assets) {
  const results=[],times=[];
  const samples=cases(src.toString().split('\n').filter(Boolean).map(s=>JSON.parse(s)));
  for(const {key,markdown,config,resources} of samples) {
    const build=()=>p.buildDocument({markdown,resources},config);
    const doc=build();
    const projection=excerpt(doc);
    results.push({key,...projection});
    if(['simple','running','idml-links-notes-0','idml-reference-0'].includes(key)){
      const ms=[];
      for(let i=0;i<106;i++){
        const start=performance.now();
        const value=build();
        const cost=performance.now()-start;
        if(value.pages.length!==doc.pages.length) throw Error(key);
        if(i>=5)ms.push(Math.round(cost*1e6)/1e6);
      }
      times.push({key,ms});
    }
    console.log(key,projection.pages.length,projection.areas.length,projection.lines.length);
  }
  for(const [name,data] of Object.entries({inputs:samples,expected:results,times})){
    writeFileSync(assets(name+'.ndjson'),data.map(v=>JSON.stringify(v)+'\n').join(''),{flag:'wx'});
  }
}
