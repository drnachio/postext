// Deliberately change the set of possible nested cuts by inserting a
// complete line. Do not compare only page counts or the outer rectangle.
import assert from 'node:assert/strict';
import {callouts as resources} from './insets.mjs';
export {placed} from './box-cuts.mjs';

export function* callouts(sample){
  const base=[...resources(sample)].find(r=>r.key==='insets/image/current/split');
  const picture='::resource{id="lamp"}';
  const lines=n=>Array.from({length:n},(_,i)=>'Verse '+(i+1)+'.').join('\n\n');
  const prose='A fishing boat approaches the coast. ';
  const form=(type,body,title='')=>':::callout{type="'+type+'"'+(title?' title="'+title+'"':'')+'}\n'+body+'\n:::';
  const middle='One.\n\n'+picture+'\n\nTwo.';
  for(const [name,body,options] of [
    ['three',lines(3),{}],['four',lines(4),{}],['five',lines(5),{}],
    ['six',lines(6),{}],['seven',lines(7),{}],['eight',lines(8),{}],
    ['long',lines(35),{}],['prose',prose.repeat(41),{}],['picture',middle,{}],
    ['pictures',picture+'\n\n'+picture,{}],['text-first',lines(21)+'\n\n'+middle,{}],
    ['sibling-before',lines(12),{before:'Before.'}],['sibling-after',lines(12),{after:'Afterwards.'}],
    ['once',lines(13),{before:'Before.',after:'Afterwards.'}],
    ['siblings',lines(18),{before:lines(3),after:lines(4)}],
    ['both',lines(16),{second:true}],['nested',lines(23),{level:true}],
    ['nested-prose',prose.repeat(39),{level:true}],
    ['min-outer',lines(15),{min:4}],['min-inner',lines(15),{child:4}],
    ['child',prose.repeat(21),{child:3}],['single',lines(9),{min:1,child:1,height:136}],
    ['label',lines(19),{title:'Branch'}],['outer-title',lines(19),{outer:'River'}],
    ['both-titles',lines(19),{title:'Branch',outer:'River',height:208}],
    ['local',lines(17),{leading:15}],['margins',lines(19),{gap:6}],
    ['space',lines(4)+'\n\n:::space{lines=2}\n\n'+lines(6),{}],
    ['empty',lines(11),{preface:''}],['small',lines(5),{height:140}],
    ['wide',lines(24),{columns:true,height:236}],['adjacent',lines(12),{after:picture}],
  ])for(const keep of [false,true])for(const innerKeep of [false,true]){
    const {height=175,columns=false,preface='Marée.\n\n',before='',after='',level,second,min=2,child=2,
      title,outer,leading,gap}=options;
    const config=structuredClone(base.config);
    const card=config.calloutStyles[0];
    config.page.height.value=height;
    if(columns){config.layout.layoutType='double'; config.page.width.value=780;}
    Object.assign(card,{splitMinLines:min,keepTogether:keep});
    const inner={...card,id:'inner',keepTogether:innerKeep,splitMinLines:child};
    if(leading)inner.body={lineHeight:{value:leading,unit:'pt'}};
    if(gap)inner.body={paragraphSpacing:{value:gap,unit:'pt'}};
    config.calloutStyles.push(inner,{...inner,id:'third'});
    const nested=form('inner',level?form('third',body):body,title);
    const all=[before,nested,second?form('inner',lines(8)):after].filter(Boolean).join('\n\n');
    const markdown=preface+form('card',all,outer)+'\n\nAfter.';
    const start=markdown.indexOf(nested);
    const at=markdown.indexOf(body.includes(picture)?picture:body,start);
    assert(at>0);
    const resources=markdown.includes(picture)?structuredClone(base.resources):[];
    const key='nested/'+Number(keep)+Number(innerKeep)+'/'+name;
    const row=sample({key,markdown,resources,config},at,'New context.\n\n');
    row.inspectMixed.inspectContent=true;
    yield row;
  }
}
