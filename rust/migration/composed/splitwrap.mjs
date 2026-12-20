// An exclusion that meets a paragraph continued from another frame.
// Keep the original story and masks from the receiver comparison.
import {capture} from './spacing.mjs';
import {passage,sample} from './threadwrap.mjs';

export function cases(){
  const data=[];
  const plain=passage.join(' ');
  const rich=plain.replace('chimney the sun makes a long path across the glass',
    'chimney **the sun makes a long path across the glass**')
    .replace('The first thing she does is check the water.', '[The first thing she does is check the water.](https://example.org)');
  const forced=passage.join('  \n');
  const lead=':::paragraphs{style=first}\n'+plain+'\n:::';
  for(const next of ['end','repeat','template']){
    function add(label,opts={},where='second'){
      data.push(sample(next+'-'+label,where,{next,text:plain,h:126,...opts}));
    }
    add('plain');
    add('rich',{text:rich});
    add('two',{text:rich},'both');
    add('hard',{text:forced});
    add('first',{text:lead});
    add('label',{explicit:true});
    add('left',{dy:42});
    add('right',{side:1});
    add('narrow',{w:354});
    add('wide',{w:589});
    add('deep',{ah:400});
    add('early',{dy:-57});
    add('step',{dy:83,h:210,ah:42,gap:1});
    add('middle',{pieces:3,w:382},'third');
    add('three',{pieces:3,w:382},'all');
    add('marks',{marks:true});
    add('indent',{body:{firstLineIndent:px(40),indent:px(18)}});
    add('greedy',{body:{textAlign:'justify',optimalLineBreaking:false}});
    add('optimal',{body:{textAlign:'justify',optimalLineBreaking:true}});
    add('mirrored',{settings:{direction:'rtl'}});
    add('decoration',{push:false});
    add('clear',{dy:1500});
    add('empty',{empty:true});
    add('ignored',{},'none');
  }
  return data;
}
const px=value=>({value,unit:'px'});
export function run(p,src,assets){
  capture(p,assets,cases(),['end-plain','end-hard','repeat-three','template-marks']);
}
