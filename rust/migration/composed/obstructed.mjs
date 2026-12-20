// The last forced segment may control paragraph tracking even when the
// preceding segment has a changing measure beside an obstacle.
import {capture} from './spacing.mjs';
import {cases as exclusions} from './exclusions.mjs';

const px=value=>({value,unit:'px'});
const templates=exclusions();
const base=key=>structuredClone(templates.find(c=>c.key===key));
const text=c=>c.markdown.split('slot=body}\n')[1].split('\n:::')[0];
const hard=text(base('hard-breaks'));
const plain=hard.replaceAll('*','');
function trial(key,source,options={}) {
  const {template='right',style={},width=500,clear,depth}=options;
  const item=base(template);
  item.key=key;
  item.markdown=item.markdown.replace(text(item),source);
  const frames=item.config.pageTemplates[0].frames;
  frames[0].width=px(width);
  frames[0].height=px(2790);
  item.config.page.height=px(3120);
  if(clear!==undefined)frames[1].width=px(width-clear);
  if(depth!==undefined)frames[1].height=px(depth);
  Object.assign(item.config.bodyText,style);
  return item;
}

export function cases(){
  const examples=[];
  for(const [name,source] of [['rich',hard],['plain',plain]]){
    const fixed={tightenRunts:false};
    const parts=source.split('  \n');
    examples.push(trial(name,source),trial(name+'-disabled',source,{style:fixed}),
      trial(name+'-limited',source,{style:{maxRuntTracking:6}}),
      trial(name+'-greedy',source,{style:{optimalLineBreaking:false}}),
      trial(name+'-reverse',parts.toReversed().join('  \n')),
      trial(name+'-three','Été at the river.  \n'+source),
      trial(name+'-indented',source,{style:{firstLineIndent:px(26)}}),
      trial(name+'-center',source,{style:{textAlign:'center'}}),
      trial(name+'-justified',source,{style:{textAlign:'justify'}}));
    for(const width of [312,406,445,468,480,500,531,580,620]){
      examples.push(trial(name+'-uniform-'+width,source,{template:'control',width}));
    }
  }
  for(const [name,start]of [['optimal','In'],['format','*In*'],['long','International'],
    ['greedy','In'],['one','I'],['accent','Été']]){
    for (const [clear,depth] of [[0,42],[0,83],[7,83],[25,83],[65,145],[152,83]]){
      const source=text(base('control')).replace('In ',start+' ');
      examples.push(trial([name,clear,depth].join('-'),source,{template:'full',clear,depth,
        style:{optimalLineBreaking:name!=='greedy'}}));
    }
  }
  return examples;
}

export function run(p,src,assets) {
  capture(p,assets,cases(),['rich','rich-disabled','optimal-0-83']);
}
