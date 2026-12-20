// Deliberately separate geometry in the page frame from geometry local
// to the resource. Never infer the actual rotation from the request.
import {cellStories} from './word-tables.mjs';
const cases=[];
for (const kind of ['note','figure-note']){
  const story=cellStories.find(v=>v.id==='tbl-'+kind);
  for(const [layout,settings] of [
    ['body',{}],
    ['columns',{layoutType:'double'}],
    ['vertical',{writingMode:'vertical-rl'}],
  ]){
    for(const position of ['here','auto','top','bottom']){
      for(const rotate of [undefined,'cw','ccw']){
        if(rotate&&position==='bottom')continue;
        const id=[kind,layout,position,rotate??'up'].join('-');
        const placement={position,rotate};
        cases.push({...story,id,resources:story.resources.map(r=>({...r,placement:{...r.placement,...placement}})),
          config:{layout:{layoutType:'single',...settings}},
          chapters:story.chapters.map(c=>({...c,markdown:'Start.\n\n'+c.markdown+'\n\nEnd.'}))});
      }
    }
  }
  for(const width of [.4,{unit:'mm',value:36},1]){
    for (const align of ['left','center','right','start','end']){
      for(const position of ['here','top']){
        const id=[kind,position,align,typeof width==='number'?width:'mm'].join('-');
        cases.push({...story,id,resources:story.resources.map(r=>({...r,placement:{...r.placement,position,width,align}}))});
      }
    }
  }
}
export const placements=cases;

export const turns=[];
for(const kind of ['note','figure-note']){
  const story=cellStories.find(v=>v.id==='tbl-'+kind);
  for(const [where,lead,tail] of [
    ['alone','',''],['first','','End.'],['last','Start.',''],['among','Start.','End.'],
    ['other','Start.\n\n:::pagebreak','End.'],['full','Start.','End.\n\n'+('More words. '.repeat(130))],
  ]){
    for(const mode of ['cw','ccw','vertical-rl']){
      for(const position of ['auto','bottom']){
        const id=[kind,where,mode,position].join('-');
        const vertical=mode==='vertical-rl';
        turns.push({...story,id,resources:story.resources.map(r=>({...r,placement:{position,...(!vertical?{rotate:mode}:{})}})),
          config:{layout:{layoutType:'single',...(vertical?{writingMode:mode}:{})}},
          chapters:story.chapters.map(c=>({...c,markdown:[lead,c.markdown,tail].filter(Boolean).join('\n\n')}))});
      }
    }
  }
}

// Each story changes the column count at a different point. Preserve
// the first and last section, adjacent wide objects and return to text.
export const spans=[];
for(const kind of ['note','figure-note']){
  const story=cellStories.find(v=>v.id==='tbl-'+kind);
  for(const [name,placement] of [
    ['page',{position:'here',span:'page'}],
    ['turn',{position:'auto',rotate:'cw'}],
    ['full',{position:'top',span:'column',columns:2}],
    ['narrow',{position:'top',span:'column',columns:1}],
  ]){
    for(const [where,lead,tail] of [
      ['alone','',''],['first','','End.'],['last','Start.',''],['among','Start.','End.'],
    ]){
      spans.push({...story,id:[kind,name,where].join('-'),
        resources:story.resources.map(r=>({...r,placement})),config:{layout:{layoutType:'double'}},
        chapters:story.chapters.map(c=>({...c,markdown:[lead,c.markdown,tail].filter(Boolean).join('\n\n')}))});
    }
  }
}

// Check closing balance against page-wide reservations on empty,
// one-paragraph and multi-paragraph closing pages.
export const bands=[];
for(const kind of ['note','figure-note']){
  const story=cellStories.find(v=>v.id==='tbl-'+kind);
  for(const position of ['auto','top','bottom']){
    for(const enabled of [false,true])for(const count of [0,1,2,3,4,8]){
      for (const index of new Set([0,Math.floor(count/2),count])){
        const id=[kind,position,enabled?'balanced':'ragged',count,index].join('-');
        bands.push({...story,id,
          resources:story.resources.map(r=>({...r,placement:{position,span:'page'}})),
          config:{layout:{layoutType:'double'},headings:{balancing:{enabled}}},
          chapters:story.chapters.map(c=>{
            const paragraphs=Array.from({length:count},(_,i)=>'Line '+(i+1)+'.');
            paragraphs.splice(index,0,c.markdown);
            return {...c,markdown:paragraphs.join('\n\n')};
          }),
        });
      }
    }
  }
}

// Independent controls for adjacent columns, numeric strings and
// the distinction between page-wide and part-width bands.
export const groups=[];
for(const kind of ['note','figure-note']){
  const story=cellStories.find(v=>v.id==='tbl-'+kind);
  for(const columnCount of [3,4]){
    for(const position of ['auto','top','bottom']){
      for(const size of [2,'3',5]){
        for(const count of [1,2,3,7]){
          const id=[kind,columnCount,position,size,count].join('-');
          groups.push({...story,id,
            resources:story.resources.map(r=>({...r,placement:{position,columns:size}})),
            config:{layout:{layoutType:'multiple',columnCount}},
            chapters:story.chapters.map(c=>{
              const paragraphs=Array.from({length:count},(_,i)=>'Row '+(i+1)+'.');
              paragraphs.splice(Math.floor(count/2),0,c.markdown);
              return {...c,markdown:paragraphs.join('\n\n')};
            }),
          });
        }
      }
    }
  }
}
