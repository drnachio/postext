// Terminal inset notes have no following body line to test their cost.
// Include the same control with a following line and a true vertical spread.
import assert from 'node:assert/strict';
import {callouts as cuts} from './note-cuts.mjs';
export {placed} from './column-notes.mjs';

export function* callouts(sample){
  const templates=[...cuts(sample)];
  const examples=[
    ['full','full',191],['tight','tight',191],['fit','tight',199.5],
    ['shortByPoint02','tight',199.48],['room','short',191],
    ['box','boxed',191],['continued','cut',191],['second','last',191],
    ['longBox','boxLong',191],['nested','groupInBox',191],
    ['parallel','full',191,{parallel:true}],['prose','direct',191],
    ['follows','full',191,{follows:true}],['prior','full',215,{prior:true}],
    ['two','full',191,{two:true}],['one','full',191,{one:true}],
  ];
  let count=0;
  for(const [name,base,height,opt={}] of examples)for(const mode of ['single','double','vertical','spread']){
    const template=templates.find(r=>r.key==='carry/'+(mode==='double'?'double':'single')+'/191/'+base);
    const config=structuredClone(template.config);
    config.page.height.value=height;
    if(mode==='spread'||mode==='vertical'){
      config.layout.writingMode='vertical-rl';
      [config.page.width,config.page.height]=[config.page.height,config.page.width];
    }
    let markdown=template.markdown;
    if(!opt.follows)markdown=markdown.replace('\n\nAfter.','');
    if(opt.parallel)markdown=markdown.replace('count=2','count=2 breaks=11');
    if(opt.prior)markdown=markdown.replace('Marée.', 'Marée[^p].')+'\n\n[^p]: Earlier.';
    if(opt.two)markdown=markdown.replace('Shore[^n].\n\nRoad[^m].','Shore[^n]. Road[^m].\n\nRow.');
    if(opt.one)markdown=markdown.replace('Road[^m].','Road.').replace('\n\n[^m]: Next to the road.','');
    if(mode==='spread'){
      config.footnotes={placement:'spread'};
      markdown='Ocean.\n\n:::pagebreak\n\n'+markdown;
    }
    const key='last/'+mode+'/'+name;
    const row=sample({key,markdown,resources:[],config},markdown.indexOf('Shore[^n]'),'New context.\n\n');
    row.inspectLast=true;
    row.inspectNotes=true;
    count++;yield row;
  }
  assert.equal(count,64);
}
