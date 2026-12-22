// Placed frame, unassigned prose, failed inheritance and unknown
// templates share the outer page fence. A final fence by itself need
// not open another sheet. Compare the same insertion at the boundary.
export function* recoveries(sample){
  const px=value=>({value,unit:'px'});
  const story='The headland came into view.';
  const inside='A lamp shone across the bay.';
  const before='A page of bearings.';
  const tail='On a separate sheet.';
  const frame={name:'ink',width:px(520),height:px(340)};
  const list={
    unknown:[],
    cycle:[{id:'p',extends:'sub'},{id:'sub',extends:'p'}],
    loose:[{id:'p',frames:[frame]}],
    flow:[{id:'p',frames:[{...frame,flow:true}]}]
  };
  const page=(words=story)=>'::::page{template="p"}\n'+words+'\n::::';
  const assigned=':::frame{slot="ink"}\n'+inside+'\n:::';
  const empty=page('');
  const nested=page(':::callout{style="note"}\n'+inside+'\n:::\n\n'+story);
  const forced=':::pagebreak';
  const inputs={
    only:[page()], before:[before,page()], after:[page(),tail],
    both:[before,page(),tail], none:[before,empty,tail], blank:[empty],
    pair:[before,page(),page(inside),tail], end:[page(),page(inside)],
    bound:[page(assigned),tail], unbound:[page(assigned+'\n\n'+story),tail],
    explicit:[before,forced,page(),forced,tail], nested:[before,nested,tail],
    overflow:[before,page((story+' ').repeat(21)),tail],
    columns:[before,page(),tail],
  };
  for(const [name,pageTemplates] of Object.entries(list))for(const [id,pieces] of Object.entries(inputs)){
    const markdown=pieces.join('\n\n');
    const config={layout:{layoutType:id==='columns'?'double':'single'},
      bodyText:{hyphenation:{enabled:false}},pageTemplates};
    const row={key:'recover/'+name+'/'+id,config,markdown,resources:[]};
    const at=markdown.indexOf(tail);
    yield at<0?sample(row,markdown.length,'\n\n'+tail):sample(row,at,'New material from the logs. ');
  }
}
