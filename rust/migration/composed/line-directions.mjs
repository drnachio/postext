// The text item's rectangle is the unturned box. Place its intervals
// on the sheet before comparing with native caret or selection geometry.
import { strict as assert } from 'node:assert';

export function collect(add,body,code,pt){
  const literal=code('echo');
  const label='Write '+literal+' here.';
  const link='Write ['+literal+'](https://example.org/) here.';
  const before='First word then ';
  const across=before+literal+' here again with several other words.';
  for(const [mode,direction] of [['ltr','ltr'],['rtl','rtl'],['vertical','ltr']]){
    for(const textAlign of ['left','right','start','end','center','justify']){
      const vertical=mode==='vertical';
      const opts={direction,bodyText:{...body,textAlign},
        layout:{layoutType:'single',...(vertical?{writingMode:'vertical-rl'}:{})}};
      const row=(name,markdown,settings={},config={})=>{
        const measure=['left','justify'].includes(textAlign)&&['word','code','flow','frame'].includes(name);
        add([mode,name,textAlign].join('-'),markdown,{...settings,measure,config:{...opts,...config}});
      };
      row('word','Write echo here.');
      row('unstyled',label,{inline:null});
      row('code',label);
      row('linked',link);
      row('strong','Write **'+literal+'** here.');
      row('flow',across,{width:112});
      row('quoted','> '+label);
      row('frame',label,{width:167,frame:true});
      row('named','::::page{template=p}\n:::frame{slot=text}\n'+link+'\n:::\n::::',
        {width:191},{pageTemplates:[{id:'p',frames:[{name:'text',x:pt(5),y:pt(11),width:pt(161),height:pt(201)}]}]});
      if(!vertical){
        for(const dir of ['ltr','rtl']){
          row('as'+dir,':::paragraphs{dir='+dir+'}\n'+label+'\n:::');
          row('plain'+dir,':::paragraphs{dir='+dir+'}\nWrite echo here.\n:::');
        }
        row('ar','مرحبا '+literal+' هنا.',{},{bodyText:{...opts.bodyText,fontFamily:'Plex Arabic'}});
        row('he','שלום '+literal+' כאן.',{},{bodyText:{...opts.bodyText,fontFamily:'Plex Hebrew'}});
      }
    }
  }
}

function pageBox(item,x,y,w,h){
  if(!item.rotate)return [x,y,w,h];
  assert.equal(item.rotate,90);
  const b=item.bbox, cx=b.x+b.width/2, cy=b.y+b.height/2;
  return [cx-(y+h-cy), cy+(x-cx),h,w];
}

export function project(p,doc,source){
  const words=[],ranges=[],labels=[],boxes=[],stops=[],inner=[],hits=[],highlights=[],slices=[];
  for(const block of doc.blocks)for(const l of block.lines){
    words.push([block.pageIndex,l.text]);
    ranges.push([l.sourceStart,l.sourceEnd]);
  }
  for(const page of p.documentDisplayList(doc))for(const item of page.items){
    if(item.kind!=='text')continue;
    for(const line of item.lines)for(const run of line.runs){
      if(run.text!=='echo')continue;
      const b=run.inline?.box;
      const x=run.x+(b?.dx??0), width=b?.width??run.width;
      const pt=pageBox(item,x,line.baseline,width,0);
      labels.push([page.index, item.rotate?pt[1]:pt[0], width]);
      if(b)boxes.push(pageBox(item,x,line.baseline-b.ascent,width,b.ascent+b.descent));
    }
  }
  const pos=source.indexOf('echo');
  assert(pos>=0);
  for(const i of [0,1,2,3,4]){
    const c=p.caretRect(doc,pos+i,{affinity:i===4?'upstream':'downstream'});
    const out=i===0||i===4?stops:inner;
    if(!c){out.push(null);hits.push(null);continue;}
    const x=(c.from.x+c.to.x)/2,y=(c.from.y+c.to.y)/2;
    out.push([c.pageIndex,x,y]);
    hits.push(p.caretAt(doc,c.pageIndex,x,y)?.offset??null);
  }
  for(const [start,end,out] of [[pos,pos+4,highlights],[pos+1,pos+3,slices]]){
    for(const {pageIndex,rect:r} of p.rangeRects(doc,{start,end}))out.push([pageIndex,r.x,r.y,r.width,r.height]);
  }
  const result={words,ranges,labels,boxes,stops,inner,hits,highlights,slices};
  if(process.argv.includes('--corrected-labels')){
    result.padding=[];
    if(boxes.length){
      const [x,y,w,h]=boxes[0], vertical=h>w;
      for(const inset of [0.5,1.8])for(const end of [false,true]){
        const a=vertical?x+w/2:x+(end?w-inset:inset);
        const b=vertical?y+(end?h-inset:inset):y+h/2;
        const hit=p.caretAt(doc,labels[0][0],a,b);
        const c=hit&&p.caretRect(doc,hit.offset,{affinity:hit.affinity});
        result.padding.push(c?[hit.offset,(c.from.x+c.to.x)/2,(c.from.y+c.to.y)/2]:null);
      }
    }
  }
  return result;
}
