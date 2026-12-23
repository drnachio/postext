// Track logical ownership independently of a later ::resource directive.
// Each edit moves all source ranges by eight bytes and seven UTF-16 units.
export function* citations(row){
  const point='See :ref{id="lamp"}.';
  const decl='::resource{id="lamp"}';
  const panel=':::callout\n'+point+'\n\nInside.\n:::';
  const ref=':ref{id="chart"}';
  const note='[^n]: '+point;
  const templates=[
    ['implicit',[point]],
    ['early',[decl,point]],
    ['next',[point,decl]],
    ['late',[point,'Between.',decl]],
    ['repeat',[point,'Again. '+point,decl]],
    ['alias',[point.replace('lamp','fig:lamp'),'Between.',decl]],
    ['list',['- '+point+'\n- Last.']],
    ['heading',['# '+point,'The opening paragraph.']],
    ['chain',['# '+point,'## Port','The opening paragraph.']],
    ['box',[panel]],
    ['nested',[':::callout\nPlate.\n\n'+panel+'\n\nMore.\n:::']],
    ['group',[':::paragraphs\n'+point+'\n\nLast.\n:::']],
    ['columns',[':::columns{count=2}\n'+point+'\n\nLast.\n:::']],
    ['formula',[point+'\n$$x$$\ncontinues.']],
    ['pair',[ref+' '+point,'Between.',decl]],
    ['two',[point,'See '+ref+'.',decl]],
    ['note',['Text[^n].',note]],
    ['note-body',['Text[^n].',point,note]],
    ['default',[point,'Between.',decl]],
  ];
  for(const [which,blocks] of templates){
    const markdown=['Port.',...blocks,'After the picture.'].join('\n\n');
    const config={...row.config};
    const lamp={...row.resources[0],bitmap:{...row.resources[0].bitmap,height:80},placement:{position:'paragraph'}};
    if(which==='default'){
      delete lamp.placement;
      config.resourceTypes=[{id:'figure',name:'Figure',captionPrefix:'Fig.',defaultPlacement:{position:'paragraph'}}];
    }
    const resources=[lamp];
    if(markdown.includes(ref))resources.push({...lamp,id:'chart',caption:'Chart.',bitmap:{...lamp.bitmap,fileId:'chart.png'}});
    yield {key:'cite/'+which,markdown,resources,config,at:0,inspectGrowth:{ordinary:true,cited:true,start:0,insert:'Modèle '}};
  }
}
