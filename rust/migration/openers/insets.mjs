// Compare resource gaps on both sides, including removal of a
// preceding paragraph and the first visible paragraph after a frame.
import assert from 'node:assert/strict';
import {callouts as styles} from './callout-pages.mjs';
import {placed as statements} from './statement-pages.mjs';

export function* callouts(sample){
  const base=[...styles(sample)].at(-1);
  assert.equal(base.key,'tabs/run-in');
  const table='| East | West |\n| --- | --- |\n| Bay | Bar |';
  const picture='::resource{id="lamp"}';
  const lamp={id:'lamp',typeId:'figure',kind:'bitmap',altText:'Brass lantern',createdAt:0,updatedAt:0,
    bitmap:{fileId:'lamp.png',format:'png',width:342,height:54},
    placement:{position:'here',span:'column'}};
  const frame=(body,type='card')=>':::callout{type="'+type+'"}\n'+body+'\n:::';
  for(const [kind,obj] of [['table',table],['image',picture]]){
    for(const mode of ['current','around','above','disabled']){
      for(const name of ['only','first','middle','last','outer','local','nested','space','large','split','mark','adjacent']){
        const config=structuredClone(base.config);
        const card=config.calloutStyles[0];
        delete card.numbering;
        if(mode==='above'||mode==='around')config.layout.inlineResourceGap=mode;
        if(mode==='disabled')config.layout.inlineResourceGapInBoxes=false;
        if(name==='mark'){
          card.numbering={label:'Lemma',placement:'runIn'};
          card.endMark='x';
        }
        if(name==='local'||name==='nested'){
          card.body={lineHeight:{value:17,unit:'pt'}};
          config.calloutStyles.push({...card,id:'inner',body:{lineHeight:{value:15,unit:'pt'}}});
        }
        if(name==='large')card.body={paragraphSpacing:{value:19,unit:'pt'}};
        if(name==='split'){
          config.page.height.value=175;
          card.keepTogether=false;
        }
        const before=['only','first','mark'].includes(name)?'':'Before.\n\n';
        const space=name==='space'?':::space{lines=2}\n\n':'';
        const beside=name==='adjacent'?'\n\n'+(kind==='table'?picture:table):'';
        const after=['only','last','mark'].includes(name)?'':'\n\n'+space+'Beyond.';
        const body=before+space+obj+beside+after;
        const main=name==='outer'?body:name==='nested'?frame(frame(body,'inner')):frame(body);
        const markdown='Marée.\n\n'+main+'\n\nAfter.';
        const at=markdown.indexOf(obj);
        const insert='New caption context.\n\n';
        const resources=markdown.includes(picture)?[structuredClone(lamp)]:[];
        assert(at>0);
        const key=['insets',kind,mode,name].join('/');
        yield {...sample({key,markdown,resources,config},at,insert),inspectInsets:true};
      }
    }
  }
}

export function placed(doc){
  const view=statements(doc),objects=[];
  for(const p of doc.pages)for(const col of p.columns)for(const b of col.blocks){
    if(b.type!=='resource'||b.hidden)continue;
    objects.push([p.index,col.index,b.contentIndex,b.bbox]);
  }
  assert(objects.length>0);
  return {...view,objects};
}
