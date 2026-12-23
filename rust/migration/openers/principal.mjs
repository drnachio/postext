// An opt-out for local fences must have no effect on a document
// that uses only the page's ordinary principal columns.
import {callouts} from './columns.mjs';

export function* pages(sample){
  const base=callouts(sample).next().value;
  for(const [name,layout] of [
    ['single',{layoutType:'single'}],
    ['double',{layoutType:'double'}],
    ['three',{layoutType:'multiple',columnCount:3}],
    ['side',{layoutType:'oneAndHalf',sideColumnRole:'text'}],
    ['floats',{layoutType:'oneAndHalf',sideColumnRole:'floats'}],
  ])for(const flowColumns of [true,false]){
    for(const n of [8,9,10,19,29,44]){
      const config=structuredClone(base.config);
      config.layout={...config.layout,...layout,flowColumns};
      config.page.width.value=540;
      config.page.height.value=162;
      const markdown=Array.from({length:n},(_,i)=>'Shore '+(i+1)+' coast.').join('\n\n');
      const key=['principal',name,Number(flowColumns),n].join('/');
      yield sample({key,markdown,resources:[],config},markdown.indexOf('Shore 5'),'New context.\n\n');
    }
  }
}
