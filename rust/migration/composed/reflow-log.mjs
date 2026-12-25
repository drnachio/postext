// reflow-log.mjs IN OUT: what 1.x says it changed to fit composed pages, and
// the frames it could not fit, one input a line. The native side is
// crates/engine/examples/reflow_log.rs.
import {readFileSync,writeFileSync} from 'node:fs';
import {p,load} from '../openers/faces.mjs';

const {composedReflowLog}=await load('composed/reflowLog');
const out=[];
for(const text of readFileSync(process.argv[2],'utf8').split('\n').filter(Boolean)){
  const r=JSON.parse(text);
  let row;
  try{
    const doc=p.buildDocument({markdown:r.markdown,resources:r.resources},r.config);
    const log=composedReflowLog(doc).map(v=>({page:v.pageIndex,template:v.template,fence:v.fenceIndex,events:v.events,lines:v.lines}));
    const short=(doc.contentWarnings??[]).filter(w=>w.kind==='frameOverflow').map(({sourceStart,sourceEnd,kind,...w})=>w);
    row={key:r.key,pages:doc.pages.length,log,short};
  }catch(error){row={key:r.key,error:String(error).slice(0,200)};}
  out.push(JSON.stringify(row));
}
writeFileSync(process.argv[3],out.join('\n')+'\n');
