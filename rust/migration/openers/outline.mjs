// Compare the rank of the exported node with the typography of the
// authored rank. Keep breaks, named overrides and link targets observable.
export async function* outlines(plain,pt,createBundle){
  const words=['Ocean','Northern','Cape','Western','Harbour','Southern','Banks','Haven','Headland'];
  const levels=Array.from({length:6},(_,i)=>({
    level:i+1,span:'column',breakBefore:{enabled:false},fontSize:pt(21-i*2),fontWeight:i%2?700:400,
    color:{model:'hex',hex:['#16243a','#30243a','#1d343b','#30271b','#2d162b','#12423c'][i]},
    lineHeight:pt(25-i*2),marginTop:pt(11+i),marginBottom:pt(7-i),
  }));
  const config={...plain,headings:{...plain.headings,levels,inlineMarks:true},
    headingStyles:[{id:'kicker',name:'Kicker',fontSize:pt(13),fontWeight:700,color:{model:'hex',hex:'#733220'}}]};
  function chapter(ranks,mode,chapter){
    return ranks.flatMap((level,i)=>{
      const style=mode==='named'&&i%2===1?' style="kicker"':'';
      const text=mode==='named'&&i===1?'**'+words[i]+'** ['+chapter+'](https://example.org/cape)':words[i]+' '+chapter;
      const title='#'.repeat(level)+' '+text+' {#shore-'+chapter+'-'+i+style+'}';
      const tail='Ocean charts. [Tides](https://example.org/tides) at dawn.';
      const marks=mode==='gaps'&&i>0?[i%2?':::space{lines=2}':':::pagebreak']:[];
      return [...marks,title,tail];
    }).join('\n\n');
  }
  for(const [name,ranks] of [
    ['ordered',[1,2,3,4,5,6]],['high',[6,6,6,6,6,6]],['twice',[1,4,4,2,6,1]],
    ['drop',[3,1,6,2,5,4]],['sibling',[2,2,4,4,4,2]],['book',[2,5,2,1,3,5]],
  ])for(const mode of ['plain','named','gaps']){
    const key=name+'-'+mode;
    let settings=config;
    if(name==='twice'||name==='ordered'){
      settings={...config,toc:{levels:levels.map(({level})=>({level}))}};
    }else if(name==='sibling'||name==='book'){
      settings={...config,headingStyles:[{...config.headingStyles[0],toc:false}]};
    }
    const markdown=chapter(ranks,mode,1);
    const rest=name==='book'?[chapter([5,4,2,4],mode,2)]:[];
    const archive=rest.length?(await createBundle({name:key,locale:'en',config:settings,
      mtime:new Date(1980,0,1),chapters:[markdown,...rest].map(markdown=>({markdown}))})).bytes:undefined;
    const start=markdown.indexOf(' ');
    const edit={start:0,end:start,text:'#'.repeat(ranks[0]===1?4:1)};
    yield {key,config:settings,lang:'en',markdown,archive,rest,edit};
  }
}
