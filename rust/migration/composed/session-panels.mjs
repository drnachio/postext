// Compare the previous edition's logical fields against protocol 1's
// fitted physical geometry. Rotation is independent of writing mode.
import {strict as assert} from 'node:assert';
import {cases as ribbons} from './ribbons.mjs';
import {cases as fit} from './ribbonfit.mjs';

const near=(x,y,n)=>assert.ok(Math.abs(x-y)<1e-6,n+' '+x+' vs '+y);

// A joined tab is in the outline of its box (ADR 353): the corners beyond
// the box, and the two where they leave it.
function tabOf(surfaces){
  for(const {bounds:[x,y,w,h],outline} of surfaces){
    const at=outline.filter(p=>p[0]!=='Z').map(p=>p.slice(-2));
    const beyond=p=>p&&(p[0]<x-1e-6||p[0]>x+w+1e-6||p[1]<y-1e-6||p[1]>y+h+1e-6);
    const own=at.filter((p,i)=>beyond(p)||beyond(at[i-1])||beyond(at[i+1]));
    if(own.length>0){
      const [xs,ys]=[0,1].map(k=>own.map(p=>p[k]));
      const [left,top]=[Math.min(...xs),Math.min(...ys)];
      return [left,top,Math.max(...xs)-left,Math.max(...ys)-top];
    }
  }
  return surfaces.at(-1).bounds;
}

function checkFrame(f,[slot,scale,x,y,tab,labels,titles],config,name){
  assert.equal(f.name,slot,name);
  near(f.scale,scale,name);
  const [left,top,width]=f.rect;
  const vertical=f.writing==='vertical-rl';
  const mirror=!vertical&&config.direction==='rtl';
  const inline=(a,b,w)=>vertical?b-top:mirror?left+width-a-w:a-left;
  const block=(a,b,w)=>vertical?left+width-a-w:b-top;
  if(tab){
    const [a,b,w,h]=tabOf(f.panel.surfaces);
    near(inline(a,b,w),(tab.x-x)*scale,name);
    near(block(a,b,w),(tab.y-y)*scale,name);
    near(vertical?h:w,tab.width*scale,name);
    near(vertical?w:h,tab.height*scale,name);
  }
  for(const [kind,lines,ref]of [['label',f.panel.label?[f.panel.label]:[],labels],['title',f.panel.title,titles]]){
    assert.equal(lines.length,ref.length,name);
    for(const [i,[text,start,advance,baseline]] of ref.entries()){
      const l=lines[i],label=name+' '+slot+' '+kind+' '+i;
      assert.equal(l.text,text.trimEnd(),label);
      assert.equal(l.role,'generated',label);
      assert.equal(l.source,null,label);
      assert.equal(l.glyphCount,l.glyphs.length,label);
      assert.ok(l.glyphCount>0,label);
      const [a,b]=l.origin;
      near(inline(a,b,l.advance),(start-x)*scale,label+' start');
      near(l.advance,advance*scale,label+' advance');
      const size=(kind==='label'?24:27)*scale;
      for(const run of l.runs)near(run.size,size,label+' size');
      const base=vertical?left+width-l.baseline+size*0.38:l.baseline-top;
      near(base,(baseline-y)*scale,label+' baseline');
    }
  }
}

export function panelCases(cases,data,fixture,checks){
  const refs=fixture('rust/migration/baseline/composed/session-panels.ndjson')
    .toString('utf8').trim().split('\n').map(l=>JSON.parse(l));
  const inputs={ribbons:ribbons(),ribbonfit:fit()};
  assert.equal(refs.length,210);
  for(const {suite,key,frames} of refs){
    const {config,markdown}=inputs[suite].find(c=>c.key===key);
    const name=suite+'-'+key;
    assert.ok(!Object.hasOwn(cases,name),name);
    data[name]=markdown;
    cases[name]=[[{op:'font',family:'EB Garamond'},'face'],
      [{op:'open',config,locale:'en'},name],[{op:'compose'}],[{op:'page',page:0,glyphs:true}]];
    checks.push(reference=>{
      const records=reference[name];
      for(const row of records)assert.ok(!row?.failure,name+' '+row?.message);
      assert.equal(records[2].pages,1,name);
      const result=records[3].composed.frames;
      assert.equal(result.length,frames.length,name);
      for(const [i,frame] of result.entries())checkFrame(frame,frames[i],config,name);
    });
  }
}

// Standalone check for an older session library, including one where
// frameTextAt is not available. Reuse the same checks as session-diff.
export function comparePanels(library,fixture,replay){
  const cases={},data={face:fixture('packages/postext-cli/fonts/EBGaramond-400.ttf')},checks=[];
  panelCases(cases,data,fixture,checks);
  const inputs=Object.fromEntries(Object.entries(data).map(([k,v])=>[k,Buffer.from(v).toString('base64')]));
  const transcript=replay(library,{cases,inputs}),errors=[];
  for(const check of checks){
    try{check(transcript);}catch(e){errors.push(e.message);}
  }
  return {total:checks.length,errors};
}

// Fixed physical points independent of the protocol's page response.
// The title on the vertical sample has two separately selectable lines.
export function panelHits(cases,data,checks){
  for(const [key,points] of [
    ['h-fit-167',[[135,176],[200,215]]],
    ['v-multi',[[1584,136],[1544,289],[1517,275]]],
    ['r-fit-187',[[1622,176],[1544,218]]],
    ['h-rotated',[[193,70],[228,134]]],
    ['r-rotated',[[1626,298],[1553,300]]],
  ]){
    const name='frame-text-'+key;
    const {config,markdown}=fit().find(e=>e.key===key);
    data[name]=markdown;
    const hit=([x,y])=>[{op:'frameTextAt',page:0,name:'body',x,y,revision:0}];
    cases[name]=[[{op:'font',family:'EB Garamond'},'face'],[{op:'open',config,locale:'en'},name],
      [{op:'compose'}],...points.map(hit),hit([0,0])];
    checks.push(reference=>{
      const records=reference[name];
      assert.equal(records[2].pages,1,name);
      for(const [i,[x,y]] of points.entries()){
        const {field,line,bounds,source}=records[i+3];
        assert.equal(field,i?'title':'label',name);
        assert.equal(line,i?i-1:0,name);
        assert.ok(bounds[0]<x&&x<bounds[0]+bounds[2]&&bounds[1]<y&&y<bounds[1]+bounds[3],name);
        const text=markdown.split(field+'="')[1].split('"')[0];
        assert.equal(markdown.slice(source.start.utf16,source.end.utf16),text,name);
        assert.equal(Buffer.from(markdown).subarray(source.start.utf8,source.end.utf8).toString('utf8'),text,name);
      }
      assert.equal(records.at(-1),null,name);
    });
  }
}
function center(frame,l){
  const [a,b,c,d,e,f]=frame.transform;
  const vertical=l.writing.startsWith('vertical');
  const x=l.origin[0]+(vertical?l.bounds[2]:l.advance)/2;
  const y=l.origin[1]+(vertical?l.advance:l.bounds[3])/2;
  return [a*x+c*y+e,b*x+d*y+f];
}

export function checkPanelApi(library,face){
  const session=library.session();
  try{
    assert.equal(session.capabilities().frameText,true);
    const {config,markdown}=fit().find(v=>v.key==='v-rotated');
    session.registerFont(face,{family:'EB Garamond'});
    session.open(markdown,{config,locale:'en'});
    session.compose();
    function select(revision){
      const f=session.page(0).composed.frames[0];
      const p=center(f,f.panel.label);
      const h=session.frameTextAt(0,f.name,...p,revision);
      assert.equal(h.field,'label');
      assert.equal(h.line,0);
      assert.equal(session.frameTextAt(0,'absent',...p),null);
      assert.throws(()=>session.frameTextAt(1,f.name,...p),e=>e.code==='invalid-position');
      return h.source;
    }
    const before=select(0),text='Été 🏞';
    session.edit({chapter:0,start:before.start.utf16,end:before.end.utf16,unit:'utf16',text});
    assert.throws(()=>session.frameTextAt(0,'body',0,0,0),e=>e.code==='stale-revision');
    const after=select(1);
    assert.equal(after.end.utf16-after.start.utf16,text.length);
    assert.equal(after.end.utf8-after.start.utf8,Buffer.byteLength(text));
  }finally{session.close();}
}
