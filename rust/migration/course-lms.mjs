// Run SCORM packages in scorm-again, an open run-time of SCORM 1.2 and 2004,
// in a Chrome without a window that has a profile of its own.
//
//   npm pack scorm-again && tar xzf scorm-again-*.tgz      (in a new folder)
//   node rust/migration/course-lms.mjs PACKAGE/dist COURSE.zip...
//
// `course-player.mjs` gives the player an API of a few lines. Here the API is
// that of a library that LMS products use, with its checks of every element,
// and the pages are drawn and pressed. For each course it reads the units from
// the manifest and, in each, opens the launch page, answers wrong and right
// where the unit has a question of options, leaves, and comes back with the
// data that the LMS kept and an empty storage in the browser. It requires that
//
//   - the session starts and ends once, and no call of the player has an error;
//   - the score and the status follow the answers;
//   - the status, the score and the answers are those of before on the return.
//
// Nothing goes to the network: every address is answered from the packages.
// scorm-again is MIT. It is no dependency of the repository.
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';
import {basename,join} from 'node:path';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
import {onPage} from './session-browser.mjs';
const {unzipSync}=createRequire(new URL('../../packages/postext-scorm/package.json',import.meta.url))('fflate');

const [library,...courses]=process.argv.slice(2);
if(!courses.length)throw Error('usage: course-lms.mjs SCORM-AGAIN/dist COURSE.zip...');
const version=JSON.parse(readFileSync(join(library,'../package.json'))).version;
const TYPES={html:'text/html',xhtml:'application/xhtml+xml',js:'text/javascript',css:'text/css',svg:'image/svg+xml',
  xml:'text/xml',xsd:'text/xml',
  json:'application/json',png:'image/png',jpg:'image/jpeg',webp:'image/webp',woff2:'font/woff2',ttf:'font/ttf',otf:'font/otf'};
const LMS=`<!doctype html><meta charset="utf-8"><title>LMS</title><link rel="icon" href="data:,">
<script src="/again/scorm12.js"></script><script src="/again/scorm2004.js"></script>
<iframe id="sco" style="width:900px;height:700px"></iframe>`;

// What the page of the LMS does, sent to it as text.
const lms=()=>{
  window.manifest=async()=>{
    const doc=new DOMParser().parseFromString(await (await fetch('/course/imsmanifest.xml')).text(),'text/xml');
    const named=(at,name)=>[...at.getElementsByTagName('*')].filter(e=>e.localName===name);
    const files=new Map(named(doc,'resource').map(r=>[r.getAttribute('identifier'),r.getAttribute('href')]));
    const number=(item,...names)=>names.map(n=>named(item,n)[0]?.textContent.trim()).find(Boolean)??'';
    return {schema:named(doc,'schemaversion')[0]?.textContent??'',
      items:named(doc,'item').filter(i=>i.getAttribute('identifierref')).map(i=>({href:files.get(i.getAttribute('identifierref')),
        mastery:number(i,'masteryscore'),measure:number(i,'minNormalizedMeasure')}))};
  };
  window.launch=async(href,modern,kept,item)=>{
    const api=new window[modern?'Scorm2004API':'Scorm12API']({autocommit:false,logLevel:5});
    const resume=kept?'resume':'ab-initio';
    const cmi=modern
      ?{learner_id:'1',learner_name:'Reader',entry:resume,scaled_passing_score:item.measure,...kept}
      :{core:{student_id:'1',student_name:'Reader',entry:resume,...kept?.core},
        student_data:{mastery_score:item.mastery},suspend_data:kept?.suspend_data??''};
    api.loadFromJSON({cmi});
    const calls={start:0,end:0,commits:0,errors:[]};
    const names=modern?['Initialize','GetValue','SetValue','Commit','Terminate','GetLastError','GetErrorString','GetDiagnostic']
      :['LMSInitialize','LMSGetValue','LMSSetValue','LMSCommit','LMSFinish','LMSGetLastError','LMSGetErrorString','LMSGetDiagnostic'];
    const host={};
    for(const [i,name] of names.entries())host[name]=(...args)=>{
      const out=api[name](...args);
      if(i===0)calls.start++;
      if(i===3)calls.commits++;
      if(i===4)calls.end++;
      if(i<5){
        const error=String(api[names[5]]());
        // 403 of 2004: an element that has no value yet.
        if(error!=='0'&&!(modern&&i===1&&error==='403'))
          calls.errors.push(`${name}(${args.map(a=>String(a).slice(0,60)).join(', ')}): ${error} ${api[names[6]](error)}`);
      }
      return out;
    };
    delete window.API;delete window.API_1484_11;
    window[modern?'API_1484_11':'API']=host;
    window.run={api,calls,modern};
    localStorage.clear();
    const frame=document.getElementById('sco');
    await new Promise(done=>{frame.onload=done;frame.src='/course/'+href;});
  };
  // The documents of the unit that is open, the launch page first.
  const documents=()=>{
    const all=[];
    const add=w=>{try{all.push(w.document);for(let i=0;i<w.frames.length;i++)add(w.frames[i]);}catch{}};
    add(document.getElementById('sco').contentWindow);
    return all;
  };
  const question=()=>{
    for(const doc of documents()){
      const data=doc.querySelector('script.pt-exercises');
      const toggles=[...doc.querySelectorAll('.pt-ex-toggle[data-pt-slot]')];
      if(!data||!toggles.length)continue;
      const all=JSON.parse(data.textContent).exercises;
      // A slot has the key of its question and, after it, the one of its option.
      const key=t=>t.dataset.ptEx+' '+t.dataset.ptSlot.replace(/o\d+$/,'');
      const own=toggles.filter(t=>key(t)===key(toggles[0]));
      const bar=doc.querySelector('.pt-ex-bar button');
      return {doc,own,bar,all};
    }
  };
  window.asks=()=>{
    const q=question();
    return q?{toggles:q.own.length,exercises:q.all.length,on:q.own.map(t=>t.getAttribute('aria-checked')==='true')}:null;
  };
  // Only that option is on: a question with several answers keeps the ones pressed before.
  window.press=n=>{
    for(const [i,t] of question().own.entries())
      if((t.getAttribute('aria-checked')==='true')!==(i===n)&&(i===n||t.getAttribute('role')!=='radio'))t.click();
  };
  window.check=()=>{const b=question().bar;b.click();return b.textContent;};
  window.state=()=>{
    const {api,modern,calls}=window.run;
    const get=k=>modern?api.GetValue(k):api.LMSGetValue(k);
    return {score:get(modern?'cmi.score.scaled':'cmi.core.score.raw'),status:get(modern?'cmi.success_status':'cmi.core.lesson_status'),
      kept:get('cmi.suspend_data'),calls:structuredClone(calls)};
  };
  window.leave=async()=>{
    const frame=document.getElementById('sco');
    await new Promise(done=>{frame.onload=done;frame.src='about:blank';});
    const {api,calls}=window.run;
    return {calls:structuredClone(calls),cmi:JSON.parse(JSON.stringify(api.renderCMIToJSONObject().cmi))};
  };
};

let failed=0;
for(const course of courses){
  const files=unzipSync(new Uint8Array(readFileSync(course)));
  const answer=path=>{
    if(path==='/')return {contentType:'text/html',body:LMS};
    if(path.startsWith('/again/'))return {contentType:'text/javascript',body:readFileSync(join(library,basename(path)))};
    const file=path.startsWith('/course/')?files[decodeURIComponent(path.slice(8))]:undefined;
    return file?{contentType:TYPES[path.split('.').pop()]??'application/octet-stream',body:Buffer.from(file)}:null;
  };
  const missing=[],faults=[];
  await onPage(async page=>{
    page.on('pageerror',e=>faults.push(`script: ${e.message}`));
    await page.evaluate(lms);
    const {schema,items}=await page.evaluate(()=>window.manifest());
    const modern=!/^1\.2/.test(schema);
    const count={units:0,answered:0,wrong:0};
    if(!items.length)faults.push('the manifest has no unit');
    // The player waits a moment before it reports a page or an answer.
    const settle=()=>new Promise(r=>setTimeout(r,700));
    for(const item of items){
      const step=async(name,test)=>{
        try{await test();}
        catch(e){faults.push(`${item.href}, ${name}: ${e.message.replace(/\s+/g,' ').slice(0,300)}`);}
      };
      await page.evaluate((h,m,i)=>window.launch(h,m,null,i),item.href,modern,item);
      await page.waitForFunction(()=>window.run.calls.start>0,{timeout:20000}).catch(()=>{});
      await settle();
      count.units++;
      const asks=await page.evaluate(()=>window.asks());
      let right=-1;
      if(asks&&asks.exercises===1)await step('answers',async()=>{
        // Each option is tried until the unit is passed: the page does not say which is right.
        for(let n=0;n<asks.toggles&&right<0;n++){
          await page.evaluate(n=>{window.press(n);window.check();},n);
          await settle();
          const now=await page.evaluate(()=>window.state());
          if(+now.score===(modern?1:100)){
            right=n;
            assert.equal(now.status,'passed');
            count.answered++;
          }else{
            assert.equal(+now.score,0,'score of a wrong answer');
            assert.equal(now.status,'failed');
            count.wrong++;
          }
        }
        assert.ok(right>=0,'no option passes the unit');
      });
      const before=await page.evaluate(()=>window.state());
      const left=await page.evaluate(()=>window.leave());
      await step('end',()=>{
        assert.deepEqual([left.calls.start,left.calls.end],[1,1],'one start and one end');
        assert.ok(left.calls.commits>0,'nothing was sent to the LMS');
        assert.deepEqual(left.calls.errors,[]);
      });
      await page.evaluate((h,m,k,i)=>window.launch(h,m,k,i),item.href,modern,left.cmi,item);
      await settle();
      await step('return',async()=>{
        const again=await page.evaluate(()=>window.state());
        assert.deepEqual([again.score,again.status],[before.score,before.status]);
        assert.deepEqual(again.calls.errors,[]);
        if(right>=0)assert.deepEqual((await page.evaluate(()=>window.asks())).on.indexOf(true),right,'the answer that was given');
      });
      await page.evaluate(()=>window.leave());
    }
    console.log(`${basename(course)}: SCORM ${schema}, ${count.units} units, `
      +`${count.answered} passed by an answer after ${count.wrong} wrong ones, `
      +(faults.length||missing.length?'with faults':'all as asked'));
  },{answer:path=>{const out=answer(path);if(!out&&!missing.includes(path))missing.push(path);return out;}});
  for(const text of [...faults,...missing.map(m=>`not in the package: ${m}`)])console.log('  '+text);
  failed+=faults.length+missing.length;
}
console.log(`scorm-again ${version}`);
process.exitCode=failed?1:0;
