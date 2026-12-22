// The twelve shorthands for which the first complete sheet replay
// reported a missing font. Compare the same physical files directly.
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {capture} from './capture.mjs';
import {fonts,manifest,missing} from './faces.mjs';

assert(process.argv.includes('--illustrated'));
const sizes=[6.0750223214285715,6.8850252976190465,6.3000231481481475];
function* requests(){
  for(const [index,list]of [
    ['Playpen Sans Arabic','Comic Neue','Zen Antique','ZCOOL KuaiLe'],
    ['Playpen Sans Arabic','Zen Antique','Noto Sans SC','italic Comic Neue'],
    ['700 Playpen Sans Arabic','Playpen Sans Arabic','700 Comic Neue','Comic Neue']
  ].entries()){
    for(const name of list){
      const prefix=/^(?:700 |italic )/.exec(name)?.[0]??'';
      const family=name.slice(prefix.length);
      const italic=prefix==='italic ',weight=prefix==='700 '?700:400;
      const file=manifest.find(f=>f.family===family&&f.italic===italic&&f.weight===weight);
      const text=family==='Playpen Sans Arabic'?'س':family==='Comic Neue'?'M':'本';
      for(const size of [sizes[index],8+index]){
        const key=prefix+size+'px '+family;
        yield {key,text,size,path:file.path,sha256:file.sha256};
      }
    }
  }
}

const hb=fonts.instantiateHarfBuzzSync();
const ctx=new OffscreenCanvas(1,1).getContext('2d');
capture('precision',requests(),(_,{key,text,size,path},time)=>{
  const bytes=readFileSync(join(process.env.POSTEXT_SHEET_FONTS,path));
  const file=hb.openFont(bytes,{});
  const advance=hb.measure(file,text).advance;
  assert(advance>0);
  const expected=advance*size/file.upem;
  missing.clear();
  ctx.font=key;
  const observed=time('width',()=>ctx.measureText(text).width);
  const unmeasured=missing.has(key);
  if(!process.argv.includes('--legacy')||size>=8){
    assert.equal(unmeasured,false,key);
    assert.equal(observed,expected,key);
  }else{
    assert.equal(unmeasured,true,key);
    assert.notEqual(observed,expected,key);
  }
  return {advance,upem:file.upem,expected,observed,unmeasured};
});
