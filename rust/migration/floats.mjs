// Compare float reservations independently of text projection and hashes.
const reference = id => 'See :ref{id="'+id+'"}.';
const explicit = id => '::resource{id="'+id+'"}';
const cases=[];
const picture = (id,position,kind='svg',span='column')=>({
  id,typeId:'figure',kind,createdAt:0,updatedAt:0,altText:id,caption:'',
  placement:{position,span},
  [kind]:{fileId:id+'.'+(kind==='bitmap'?'png':'svg'),width:120,height:30,...(kind==='bitmap'?{format:'png'}:{})},
});
for (const kind of ['svg','bitmap']) for (const pos of ['auto','bottom']) for(const hug of [false,true]) {
  const key=kind+'-'+pos+'-'+hug;
  const attributes=[picture('map',pos,kind)];
  cases.push([key,reference('map')+'\n\nAfter.',attributes,hug]);
  cases.push([key+'-after','Before.\n\n'+reference('map')+'\n\nAfter.',attributes,hug]);
}
for(const pos of ['top','auto','bottom']){
  const one=[picture('map',pos)];
  cases.push(['first-'+pos,explicit('map')+'\n\nAfter.',one,true]);
  cases.push(['inline-'+pos,'Before.\n\n'+explicit('map')+'\n\nAfter.',one,true]);
}
cases.push(['stack',reference('map')+' '+reference('plan')+'\n\nAfter.',[picture('map','auto'),picture('plan','auto')],true]);
cases.push(['citing-heading','# Book\n\n'+reference('map')+'\n\nAfter.',[picture('map','auto')],true]);
cases.push(['multiple-pages',reference('map')+'\n\nAfter.\n\n:::pagebreak\n\nLast.',[picture('map','auto')],true]);
cases.push(['notes',reference('map')+'[^n]\n\nAfter.\n\n[^n]: A note.',[picture('map','auto')],true]);
export function run(p,bench=false){
  const px=n=>Math.round(n*100);
  const rect=r=>[px(r.x),px(r.y),px(r.width),px(r.height)];
  const measurements=[];
  for(const [id,markdown,resources,hugClosingFloats] of cases){
    const config={layout:{layoutType:'single',hugClosingFloats},header:{elements:[]},footer:{elements:[]}};
    const layout=()=>p.buildDocument({markdown,resources},config);
    if(bench){
      for(let i=0;i<5;i++)layout();
      const elapsed=[];
      for(let i=0;i<101;i++){const t=performance.now();layout();elapsed.push(performance.now()-t);}
      elapsed.sort((a,b)=>a-b);
      measurements.push({id,p50:elapsed[50],p95:elapsed[95],p99:elapsed[99]});
      continue;
    }
    const doc=layout();
    const reference=doc.pages.map(page=>({
      blocks:doc.blocks.filter(b=>b.pageIndex===page.index).map(b=>[b.type,...rect(b.bbox)]),
      floats:(page.floats??[]).filter(b=>b.resourceBlock).map(b=>[b.resourceBlock?.resource.id,...rect(b.bbox),...rect(b.resourceBlock.bodyRect)]),
      lines:doc.blocks.filter(b=>b.pageIndex===page.index).flatMap(b=>b.lines.map(l=>[l.text,px(l.baseline)])),
    }));
    console.log(JSON.stringify({id,markdown,resources,config,reference}));
  }
  if(bench)console.log(JSON.stringify({version:p.POSTEXT_VERSION,engine:p.activeEngineKind(),node:process.version,n:101,unit:'ms',warmup:5,measurements},null,2));
}
