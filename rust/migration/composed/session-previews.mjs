// Compare the speculation, retained update and independent layout using
// public requests. The same calls are replayed in every session host.
import {strict as assert} from 'node:assert';
import {previewInputs} from './preview-inputs.mjs';
import {inlineInputs,inlineFace,families} from './inline-inputs.mjs';

function near(a,b,name){
  assert.ok(Math.abs(a-b)<1e-8,name+' '+a+' vs '+b);
}

// Translation changes an absolute rectangle's last bits. Compare all
// corners and all six transform components, then check the other fields.
function drawing(local,placed,origin,name){
  const {transform:t,bounds:b,...rest}=local;
  const {transform:p,bounds:q,...other}=placed;
  assert.equal(p.length,6,name);
  assert.equal(q.length,4,name);
  for(let i=0;i<6;i++)near(p[i],t[i]+(i<4?0:origin[i-4]),name+' transform');
  for(let i=0;i<4;i++)near(q[i],b[i]+(i<2?origin[i]:0),name+' bounds');
  if('source' in rest){
    assert.equal(rest.source,null,name);
    assert.ok(other.source?.end.utf8>other.source?.start.utf8,name);
    other.source=null;
  }
  assert.deepEqual(rest,other,name);
}

function line(a,b,key){
  const vertical=a.writing.startsWith('vertical');
  const axis=vertical?0:1,inline=1-axis;
  for(const field of ['text','writing','rtl','advance','hyphenated','glyphs'])
    assert.deepEqual(a[field],b[field],key+' '+field);
  near(a.alignment,b.origin[inline]-b.bounds[inline],key+' alignment');
  near(a.baseline,b.baseline-b.origin[axis],key+' baseline');
  if(vertical){
    near(a.alphabeticBaseline,b.alphabeticBaseline-b.origin[axis],key+' alphabetic');
    near(a.alphabeticBaseline-a.baseline,13.68,key+' JP baseline offset');
  }else assert.ok(!('alphabeticBaseline' in a)&&!('alphabeticBaseline' in b),key);
  for(const field of ['readings','tabs']){
    assert.deepEqual(a[field],b[field]?.map(r=>({...r,source:null})),key+' '+field);
  }
  assert.equal(a.accessibleText,b.accessibleText,key);
  assert.equal(a.runs.length,b.runs.length,key);
  for(const [i,r] of a.runs.entries()){
    const {equation,chip,...run}=r,{equation:placed,chip:box,...full}=b.runs[i];
    assert.deepEqual(run,full,key+' run '+i);
    if(equation||placed)drawing(equation,placed,b.origin,key);
    if(chip||box)drawing(chip,box,b.origin,key);
  }
  assert.equal(a.codeBoxes?.length,b.codeBoxes?.length,key);
  for(const [i,{frame,...box}] of (a.codeBoxes??[]).entries()){
    const {frame:placed,...other}=b.codeBoxes[i];
    assert.deepEqual(box,other,key+' code span');
    drawing(frame,placed,b.origin,key);
    assert.equal(frame.label,null,key);
    assert.equal(frame.borderWidth,0.5,key);
    assert.deepEqual(frame.background,[236,234,228,255],key);
    const utf8=Buffer.from(a.text);
    const text=range=>utf8.subarray(...range).toString('utf8');
    assert.equal(a.runs.slice(...box.runs).map(r=>text(r.bytes)).join(''),text(box.bytes),key+' covered text');
  }
}

function predicted(key,p,page){
  assert.equal(p.revision,0,key);
  const rows=page.fragments.filter(f=>f.block?.every((n,i)=>n===p.block[i])).flatMap(f=>f.lines);
  const body=rows.filter(l=>l.role==='body');
  assert.equal(body.length,p.lines.length,key);
  for(const [i,l] of p.lines.entries())line(l,body[i],key);
  const first=p.lines[0];
  if(key==='opening'){
    assert.equal(p.opening.initial.source,null);
    for(const [role,id] of [['letter','initial'],['hanging','hanging']])
      line(p.opening.initial[role],rows.find(l=>l.role===id),key+' '+role);
  }
  if(key==='chip'){
    const chip=first.runs.find(r=>r.chip).chip;
    assert.equal(chip.field,'row.price');
    assert.equal(chip.label.text,'52.7');
    assert.equal(chip.width,70);
  }
  if(key==='leader')assert.ok(first.runs.some(r=>r.leader),key);
  if(key==='rtl')assert.equal(first.rtl,true,key);
  if(key==='math'){
    assert.equal(first.runs.find(r=>r.equation).equation.tex,'x+1',key);
    assert.ok(first.accessibleText.includes('x+1')&&!first.accessibleText.includes('\ufffc'),key);
  }
  if(key==='reduced'||key==='silent'||key==='mixed-cells'){
    const b=first.codeBoxes[0],parts=first.runs.slice(...b.runs);
    const word=Buffer.from(first.text).subarray(...b.bytes).toString();
    assert.equal(word,key==='reduced'?'iı PATH':key==='silent'?'\u00ad':'echo',key);
    if(key==='reduced'){
      assert.equal(parts[0].smallCaps,true,key);
      assert.equal(parts.at(-1).smallCaps,undefined,key);
      assert.ok(Math.abs(parts[0].size-parts.at(-1).size*0.7)<1e-8,key);
    }else if(key==='silent'){
      assert.equal(parts[0].advance,0,key);
      assert.ok(b.frame.width>0,key);
    }
  }
  if(key.startsWith('code')){
    const parts=p.lines.flatMap(l=>(l.codeBoxes??[]).map(b=>Buffer.from(l.text).subarray(...b.bytes).toString()));
    if(key==='code')assert.deepEqual(parts,['echo cacao','exit'],key);
    else{
      // Both 1.149.1 controls in code-neighbours.mjs put one word
      // per line in the narrow case. The old prediction overflowed.
      if(key==='code-wrap')assert.deepEqual(parts,['echo','cacao','and','watch','all','the','news'],key);
      else assert.equal(parts.length,4,key);
      assert.equal(parts.join(' '),'echo cacao and watch all the news',key);
    }
  }
  if(key.startsWith('cells-')){
    assert.deepEqual(first.runs.filter(r=>r.combined).map(r=>r.glyphs),[[2,4],[5,7]],key);
    assert.equal(first.runs.find(r=>r.combined).scale[0],1,key);
    assert.deepEqual(first.glyphs.map(g=>g[0]),[236,120,15,2,236,6,7,236],key);
  }
  if(key.startsWith('ruby-')){
    assert.equal(first.readings.length,3,key);
    assert.ok(first.runs.some(r=>r.readingIndex===0),key);
  }
}

export function previewCases(cases,data,fixture){
  const checks=[];
  inlinePredictions(cases,data,fixture,checks);
  for(const row of previewInputs(fixture,true)){
    const {key,fonts,markdown,changed,edit,config,locale}=row;
    const name='prediction-'+key,fresh=name+'-fresh';
    const faces=fonts.map(([family,path])=>{
      const id='predictionFace-'+family;
      data[id]??=fixture(path);
      return [{op:'font',family},id];
    });
    data[name]=markdown;
    data[fresh]=changed;
    data[name+'-edit']=edit.text;
    const open={op:'open',config,locale},compose=[{op:'compose'}],page=[{op:'page',page:0,glyphs:true}];
    const {text,...range}=edit;
    const propose={op:'preview',revision:0,...range};
    const payload=name+'-edit',source=[{op:'source',chapter:0}];
    cases[name]=[...faces,[open,name],compose,[{op:'capabilities'}],page,
      [propose,payload],[{...propose,glyphs:false},payload],[{...propose,glyphs:true},payload],
      source,page,[{...propose,op:'edit'},payload],page,source];
    cases[fresh]=[...faces,[open,fresh],compose,page];
    checks.push(reference=>{
      const [,summary,caps,before,plain,light,full,src,same,u,after,updated]=reference[name].slice(faces.length);
      assert.equal(summary.revision,0,key);
      assert.equal(caps.previewGlyphs,true,key);
      assert.deepEqual(before,same,key+' page changed during preview');
      assert.deepEqual(plain,light,key+' default');
      assert.equal(Buffer.from(src.base64,'base64').toString(),markdown,key);
      assert.equal(Buffer.from(updated.base64,'base64').toString(),changed,key);
      assert.equal(u.revision,1,key);
      assert.equal(after.revision,1,key);
      assert.deepEqual({...after,revision:0},reference[fresh].at(-1),key+' independent layout');
      if(key==='chip')assert.equal(u.reflow,'paragraph');
      assert.ok(plain.lines.every(l=>!l.runs&&!l.glyphs&&!l.codeBoxes),key+' lightweight');
      predicted(key,full,after);
    });
  }
  return reference=>{for(const check of checks)check(reference);};
}

export function checkPredictionApi(library,fixture){
  const s=library.session();
  try{
    const row=previewInputs(fixture).find(r=>r.key==='cells-vertical-rl');
    assert.equal(s.capabilities().previewGlyphs,true);
    for(const [family,path] of row.fonts)s.registerFont(fixture(path),{family});
    s.open(row.markdown,{config:row.config,locale:row.locale});
    s.compose();
    const before=s.line(0,0,0,true),edit={...row.edit,revision:0};
    assert.equal(s.preview(edit).lines[0].runs,undefined);
    assert.throws(()=>s.preview({...edit,end:999},true),e=>e.code==='invalid-position');
    assert.throws(()=>s.preview(edit,'yes'),e=>e.code==='configuration');
    const full=s.preview(edit,true);
    assert.deepEqual(s.line(0,0,0,true),before);
    s.edit(edit);
    assert.throws(()=>s.preview(edit,true),e=>e.code==='stale-revision');
    line(full.lines[0],s.line(0,0,0,true),row.key);
  }finally{s.close();}
}

// Preserve real fields in PDF, link targets and paint over revisions.
// The independent composition detects stale state. Content assertions
// stay separate, as two writers can agree on the same omission.
function inlinePredictions(cases,data,fixture,checks){
  const faces=families.map(family=>[{op:'font',family},'predictionLora']);
  data.predictionLora=fixture(inlineFace);
  const formats=['html-flow','html','epub','pdf'];
  const exports=formats.map(format=>[{op:'export',format,...(format==='pdf'?{}:{embedFonts:false})}]);
  for(const {key,row,a,b,config} of inlineInputs(fixture)){
    const name='inline-prediction-'+key,fresh=name+'-fresh';
    const start=row.indexOf(a),edit={chapter:0,start,end:start+a.length,revision:0,unit:'utf16'};
    const open={op:'open',locale:'es',config},compose=[{op:'compose'}];
    const query=[{op:'line',page:0,fragment:0,line:0,glyphs:true}];
    data[name]=row;
    data[fresh]=row.replace(a,b);
    data[name+'-edit']=b;
    cases[name]=[...faces,[open,name],compose,[{op:'capabilities'}],query,
      [{...edit,op:'preview',glyphs:true},name+'-edit'],query,
      [{...edit,op:'edit'},name+'-edit'],query,...exports];
    // PDF XMP identifies the revision. Replacing a heading with all
    // the new Markdown forces a fresh publication at the same revision.
    data.predictionHeading='# Scratch';
    const replace={op:'edit',chapter:0,start:0,end:data.predictionHeading.length,revision:0,unit:'utf16'};
    cases[fresh]=[...faces,[open,'predictionHeading'],compose,[replace,fresh],query,...exports];
    checks.push(reference=>{
      const [,,caps,old,p,same,update,current,...published]=reference[name].slice(faces.length);
      const [,,recomposed,expected,...control]=reference[fresh].slice(faces.length);
      assert.equal(recomposed.reflow,'publication',name);
      assert.equal(recomposed.revision,1,name);
      assert.equal(caps.runLinks,true,name);
      assert.equal(caps.accessibleObjects,true,name);
      if(key==='link')assert.ok(!('accessibleText' in current),name);
      else {
        for(const [item,term] of [[old,key==='field'?'52,5':'#1188aacc'],[current,key==='field'?'107,50':'#a74120']]){
          assert.equal(item.runs.find(r=>r.chip).chip.accessibleName,term,name);
          assert.equal(item.accessibleText,'Café '+term+'.',name);
          assert.ok(item.text.includes(key==='field'?'\ue1a0':'\u2064'),name);
        }
      }
      assert.deepEqual(old,same,name);
      assert.equal(p.preservesFlow,true,name);
      assert.equal(update.reflow,'paragraph',name);
      assert.deepEqual(current,expected,name+' layout');
      line(p.lines[0],current,name);
      for(const [i,format] of formats.entries()){
        assert.ok(published[i].base64?.length,name+' '+format);
        assert.equal(published[i].base64===control[i].base64,true,name+' '+format+' changed vs fresh');
      }
      const [flow,html,,pdf]=published.map((x,i)=>Buffer.from(x.base64,'base64').toString(i===3?'latin1':'utf8'));
      if(key==='link'){
        assert.equal(old.runs.find(r=>r.href)?.href,'https://example.org/cafe');
        assert.equal(current.runs.find(r=>r.href)?.href,'https://example.org/coffee');
        for(const links of [flow.matchAll(/\bhref="([^"]+)"/g),html.matchAll(/\bhref="([^"]+)"/g),pdf.matchAll(/\/URI\s*\(([^()]*)\)/g)]){
          const targets=new Set(Array.from(links,m=>m[1]));
          assert.ok(targets.has('https://example.org/coffee'),name);
          assert.ok(!targets.has('https://example.org/cafe'),name);
        }
      }else if(key==='field'){
        for(const doc of [flow,html,pdf])assert.ok(doc.includes('107,50'),name);
        assert.ok(pdf.includes('row.price'),name);
        assert.ok(flow.includes('data-pt-field="row.price"')&&!flow.includes('\ue1a0'),name);
        assert.equal(current.runs.find(r=>r.chip).chip.label.text,'107,50');
      }else{
        assert.ok(html.includes('a74120'),name);
        assert.ok(flow.includes('aria-label="#a74120"')&&!flow.includes('\u2064'),name);
        assert.deepEqual(current.runs.find(r=>r.chip).chip.background,[167,65,32,255]);
      }
    });
  }
}
