// Narrow frames force a distinction between the breaks inside a
// literal example and those in the adjoining East Asian quotation.
export function neighbours(add,body,heading,code){
  const jp={...body,fontFamily:'Noto Serif JP'};
  for(const [name,md] of [
    ['sibling','I read 私の本 and try '+code('echo')+' with it.'],
    ['before','I try '+code('echo')+' then read 私の本 and stop.'],
    ['direct','I read 私の本'+code('echo')+' and will do so.'],
    ['after','I read '+code('echo')+'私の本 and will do so.'],
    ['brackets','I read 「私の本」 and try '+code('echo')+' with it.'],
    ['double','I read 私の本 and try '+code('echo 本')+' with it now.'],
    ['internal','I read '+code('私の本')+' and try '+code('echo')+' with it.'],
    ['cjk','先生の本に'+code('echo')+'と私の名。'],
    ['joint','I read 本 and I try '+code('echo')+' now.'],
    ['plain','I read 私の本 and try echo with it.'],
  ]){
    for(const width of [25,31,37,43,47,51,55,59,63,67,71,79,89,101,113,127,162,326]){
      add('jp-'+name+'-'+width,md,{width,config:{locale:'ja',bodyText:jp},
        measure:width===59&&['sibling','double','cjk','plain'].includes(name)});
    }
  }
  for(const [id,change] of [['upper',{textTransform:'uppercase'}],['small',{smallCaps:true}],['plain',{}]]){
    for(const [key,text] of [['basic','Luz '+code('echo')+' Straße.'],['token','Luz '+code('echo PATH')+' Río.'],
       ['multi','Use '+code('echo')+' and '+code('Café')+' now.']]){
      for(const width of [52,97,320]){
        for(const target of ['head','named']){
          const head=target==='head';
          const config=head?{headings:{...heading,levels:[{...heading.levels[0],...change}]}}:
            {paragraphStyles:[{id:'note',...body,...change}]};
          const markdown=head?'# '+text:':::paragraphs{style=note}\n'+text+'\n:::';
          add([target,id,key,width].join('-'),markdown,{width,config,measure:width===97&&key==='basic'});
        }
      }
    }
  }
  for(const [id,text] of [['blank',' '],['tab','\t'],['zws','\u200b'],['soft','\u00ad'],['nbsp','\u00a0'],['wj','\u2060'],
    ['zws-inner','echo\u200btest'],['soft-inner','echo\u00adtest'],['nbsp-inner','echo\u00a0test'],['mixed','a\u200bb c d']]){
    for(const width of [38,320]){
      add('literal-'+id+'-'+width,'Do '+code(text)+' now.',{width});
    }
  }
}
