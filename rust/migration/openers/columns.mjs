// Real body fences, including the historical opt-out. Pass no resolved
// widths, cuts, stream starts, callout styles or index shifts to Rust.
import assert from 'node:assert/strict';
import {callouts as resources} from './insets.mjs';
export {placed} from './box-cuts.mjs';

const pt=value=>({value,unit:'pt'});
const paragraph='The last light shone across the bay. ';
const items=(n,body='coast.')=>Array.from({length:n},(_,i)=>'Shore '+(i+1)+' '+body).join('\n\n');
const fence=(attrs,text)=>':::columns{'+attrs+'}\n'+text+'\n:::';
const box=text=>':::callout{type="card"}\n'+text+'\n:::';
const lamp='::resource{id="lamp"}';
const list='- Sail\n- Rope\n- Anchor\n- Oar';
const verse=items(16,'one\\\nline two\\\nline three.');
const group=items(6);
const parallel='count=3 breaks="5,9"';

const examples=[
  ['plain','count=2',group],['three','count=3',group],['uneven','count=3',items(7)],
  ['single','count=1',group],['few','count=4',items(2)],['one','count=2','One.'],
  ['default','gap=18pt',group],['narrow','count=6',group,{width:240}],
  ['zero','count=2 gap=0pt',group],['unknown','count=2 flow=zigzag',group],
  ['rule','count=3 gap=24pt rule',group],['em','count=2 gap=2em rule=false',group],
  ['bad-count','count=bad',group],['limit','count=12',items(12),{width:640}],
  ['long','count=3',items(6,paragraph)],['line','count=2',paragraph.repeat(8)],
  ['top','count=2 marginTop=2em',group],['bottom','count=2 marginBottom=3em',group],
  ['start','count=2 marginTop=2em',group,{first:true}],['space','count=2 marginTop=7pt marginBottom=4pt',group,{spacing:true}],
  ['spaced','count=3',group,{spacing:true}],['no-gap','count=3 marginBottom=0pt',group,{spacing:true}],
  ['indent','count=3',items(6,paragraph),{indent:11}],['adjacent','count=2',group,{twice:true}],
  ['heading','count=2','## Cape\n\n'+group],['heading-kept','count=3',items(2)+'\n\n## Cape\n\n'+items(3)],
  ['list','count=2',list],['quote','count=2','> The shore.\n\n'+group],
  ['space-lines','count=2',items(3)+'\n\n:::space{lines=2}\n\n'+items(3)],
  ['image','count=2',items(2)+'\n\n'+lamp+'\n\n'+items(2)],
  ['note','count=2','Shore[^n].\n\n'+group,{note:true}],
  ['nested-box','count=2',items(3)+'\n\n'+box(items(2))+'\n\n'+items(3)],
  ['manual',parallel,items(12)],['specimen',parallel+' marginBottom="3em"',items(12,paragraph)],
  ['odd','count=2 breaks="3"',group],['reverse','count=3 breaks="5,2,4,4"',group],
  ['some','count=3 breaks=4',group],['past','count=3 breaks="0,1,7,9"',group],
  ['explicit','count=2 flow=parallel breaks="5"',group],['no-breaks','count=3 flow=parallel',group],
  ['snake-breaks','count=2 flow=snake breaks="3"',group],
  ['streams','count=2 breaks=9',verse,{height:163}],['verses','count=2',verse,{height:163}],
  ['split','count=2',items(28),{height:121}],['split-line','count=2',paragraph.repeat(35),{height:163}],
  ['split-rules','count=3 rule',items(45),{height:150}],['split-spaced','count=2 marginBottom=3em',items(22),{height:176,spacing:true}],
  ['split-streams',parallel,items(12,paragraph.repeat(2)),{height:163}],
  ['split-mixed','count=2 breaks=4',items(12,paragraph),{height:146}],
  ['split-first','count=2',items(19,paragraph),{first:true,height:148}],
  ['inside','count=2',group,{inside:true}],['inside-rule','count=2 rule',group,{inside:true}],
  ['inside-gap','count=3 marginTop=18pt marginBottom=14pt',group,{inside:true,beside:true}],
  ['inside-split','count=2',items(35),{inside:true,height:158}],
  ['inside-streams','count=2 breaks=9',verse,{inside:true,height:178}],
  ['inside-title','count=3',group,{inside:true,title:true}],
  ['double','count=2',group,{double:true}],['page','count=3 span=page',group,{double:true}],
  ['page-gap','count=3 span=page gap=8pt marginBottom=2em rule',group,{double:true}],
  ['page-stream',parallel+' span=page',items(12),{double:true}],
  ['double-long','count=2',items(36),{double:true,height:162}],
  ['page-long','count=3 span=page',items(42),{double:true,height:167}],
  ['page-start','count=3 span=page',group,{double:true,first:true}],
  ['page-single','count=3 span=page',group],
];

export function* callouts(sample){
  const base=[...resources(sample)].find(r=>r.key==='insets/image/current/split');
  assert.equal(examples.length,64);
  for(const [name,attrs,text,opt={}] of examples)for(const enabled of [true,false]){
    const config=structuredClone(base.config);
    const {double,first,spacing=false,indent=0,height=300,width=double?540:400}=opt;
    config.page.width=pt(width);
    config.page.height=pt(height);
    Object.assign(config.bodyText,{paragraphSpacing:spacing,firstLineIndent:pt(indent),lineHeight:pt(13)});
    Object.assign(config.layout,{layoutType:double?'double':'single',gutterWidth:pt(12),
      columnRule:{lineWidth:pt(1),color:{hex:'#ff0000',model:'hex'}}});
    if(!enabled)config.layout.flowColumns=false;
    if(opt.title)config.calloutStyles[0].title='Chart';
    if(!opt.inside&&!text.includes(':::callout'))delete config.calloutStyles;
    let group=fence(attrs,text);
    if(opt.twice)group+='\n\n'+fence('count=3',items(3));
    if(opt.inside)group=box(opt.beside?'Above.\n\n'+group+'\n\nBelow.':group);
    const markdown=(first?'':'Marée.\n\n')+group+'\n\nAfter.'+(opt.note?'\n\n[^n]: At the coast.':'');
    const at=markdown.indexOf(text);
    assert(at>=0);
    const key='columns/'+(enabled?'flow/':'legacy/')+name;
    const resources=text.includes(lamp)?structuredClone(base.resources):[];
    const row=sample({key,markdown,resources,config},at,'New context.\n\n');
    row.inspectMixed.inspectContent=true;
    yield row;
  }
}
