// Turn a running paragraph into a differently sized column. Use the
// actual font, original Markdown and a single insertion per document.
import assert from 'node:assert/strict';
import {callouts as columns} from './side-columns.mjs';
export {placed} from './closing-insets.mjs';

const prose='The last light shone across the bay. ';
const rows=n=>Array.from({length:n},(_,i)=>'Bay '+(i+1)+'.\n\n').join('');
const paragraph=n=>prose.repeat(n).trimEnd();
const linked='The [last light](https://example.org) shone across the bay. ';
const styles=[
  ['open'],['greedy',{optimal:false}],['justified',{align:'justify'}],
  ['tight',{align:'justify',optimal:false}],['reverse',{share:62}],
  ['half',{share:48.8}],['turned',{vertical:true}],['balanced',{balance:true}],
];
const stories=[
  ['wide',paragraph(28)],['narrow',rows(9)+paragraph(19)],
  ['whole',rows(8)+'*Brief* '+paragraph(6)],
  ['second',paragraph(9)+'\n\n'+paragraph(7)],
  ['quote','> '+paragraph(26)],['list','1. '+paragraph(26)],
  ['bullet','- '+paragraph(26)],['link',linked.repeat(26).trimEnd()],
  ['accents','Marée. '+('Café sur le quai. '+prose).repeat(17).trimEnd()],
  ['heading',rows(8)+'## The last light shone across the bay\n\n'+paragraph(6)],
  ['indent',paragraph(28),{indent:19}],
  ['short',rows(9)+'Across the bay.\n\n'+rows(9)+'Marée.'],
  ['note',paragraph(19)+' Road[^n]. '+paragraph(8)+'\n\n[^n]: At the coast.'],
  ['hard',Array.from({length:17},()=>paragraph(2)).join('\\\n')],
  ['orphan',rows(7)+paragraph(8),{min:3}],
  ['italic',('*The last light* shone across the bay. ').repeat(29).trimEnd()],
];

export function* callouts(sample){
  const base=columns(sample).next().value;
  let count=0;
  for(const [name,opt={}] of styles)for(const [kind,markdown,{indent=0,min}={}] of stories){
    const config=structuredClone(base.config);
    const {layout,page,bodyText}=config;
    config.headings.balancing.enabled=opt.balance??false;
    layout.sideColumnPercent=opt.share??33;
    layout.sideColumnRole='text';
    if(opt.vertical){
      layout.writingMode='vertical-rl';
      [page.width,page.height]=[page.height,page.width];
    }
    bodyText.textAlign=opt.align??'left';
    bodyText.optimalLineBreaking=opt.optimal??true;
    bodyText.firstLineIndent.value=indent;
    if(min){
      Object.assign(bodyText,{avoidOrphans:true,avoidWidows:true,orphanMinLines:min,widowMinLines:min});
    }
    const key='turns/'+name+'/text/'+kind;
    const at=markdown.indexOf('bay.');
    const row=sample({key,markdown,resources:[],config},at<0?0:at,'new ');
    row.inspectTailbands=true;
    count++;yield row;
  }
  assert.equal(count,128);
}
