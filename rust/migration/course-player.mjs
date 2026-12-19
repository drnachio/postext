// Feed launch data and the actual response keys from a native archive to
// the released player. The DOM is a test double, as in player.test.ts.
import { readFileSync } from 'node:fs';
import { strict as assert } from 'node:assert';
import { createRequire } from 'node:module';
import { runInNewContext } from 'node:vm';
import { PLAYER_SCRIPT } from '../../packages/postext-scorm/dist/index.js';
const { unzipSync } = createRequire(new URL('../../packages/postext-scorm/package.json', import.meta.url))('fflate');
class Element {
  children = [];
  classList = { add() {} };
  style = {};
  clientWidth = 800;
  clientHeight = 600;
  appendChild(c) { this.children.push(c); return c; }
  setAttribute(k,v) { this[k] = v; }
  addEventListener() {}
  getBoundingClientRect() { return { width: 800, height: 600 }; }
}
function start(data, values) {
  const events = {};
  let finishes = 0;
  let commits = 0;
  const api = {
    Initialize: () => 'true',
    GetValue: k => values.get(k) || '',
    SetValue: (k,v) => { values.set(k,v); return 'true'; },
    Commit: () => { ++commits; return 'true'; },
    Terminate: () => { ++finishes; return 'true'; },
  };
  const doc = {
    documentElement: new Element(), body: new Element(),
    createElement: () => new Element(),
    getElementById: () => ({textContent: JSON.stringify(data)}),
    querySelector: () => null, addEventListener() {},
  };
  const win = {
    document: doc, parent: null,
    addEventListener: (type, f) => { events[type] = f; },
    setTimeout: () => 1, clearTimeout() {}, innerWidth: 800, innerHeight: 600,
  };
  if (data.version === '1.2') {
    win.API = { LMSInitialize: api.Initialize, LMSGetValue: api.GetValue, LMSSetValue: api.SetValue,
      LMSCommit: api.Commit, LMSFinish: api.Terminate };
  } else win.API_1484_11 = api;
  win.parent = win.window = win.self = win;
  // Execute the local distribution only. Never run code from the archive.
  runInNewContext(PLAYER_SCRIPT,{window:win, document:doc});
  assert.equal(win.PostextScorm.live,true);
  return {...win.PostextScorm, finish() {
    events.pagehide();
    events.beforeunload();
    assert.equal(finishes,1);
    assert.ok(commits >= 1);
  }};
}
for (const version of ['1.2','2004']) for (const mode of ['fixed','reflowable']) {
  const files = unzipSync(readFileSync(process.argv[2]+'/'+version+'-'+mode+'.zip'));
  const read = path => Buffer.from(files[path]).toString();
  assert.equal(read('player/player.js'), PLAYER_SCRIPT);
  for (const n of [1,2]) {
    const data = JSON.parse(read('sco-'+n+'.html').match(/id="pt-scorm">(.+?)<\/script>/)[1]);
    const [,base,raw] = read(data.docs[0].href).match(/class="pt-exercises" data-storage-key="([^"]+)">(.+?)<\/script>/);
    const ex = JSON.parse(raw).exercises[0];
    const key = base+':'+(ex.anchor || '#'+ex.ordinal+'.'+ex.id);
    const values = new Map();
    const status = version === '1.2' ? 'cmi.core.lesson_status' : 'cmi.success_status';
    const score = version === '1.2' ? 'cmi.core.score.raw' : 'cmi.score.scaled';
    const first = start(data,values);
    first.result({event:'check',key:key+'.other',right:1,total:1});
    assert.ok(!values.has(score));
    first.result({event:'check',key,right:0,total:1});
    assert.equal(values.get(status),'failed');
    const slots = ex.slots.map(s => ({kind:s.kind,solution:s.correct,value:s.correct}));
    const answer = JSON.stringify({v:slots[0].value, checked:true});
    first.store.setItem(key,answer);
    first.result({event:'check',key,right:1,total:1,slots});
    assert.equal(values.get(score),version === '1.2'?'100':'1');
    assert.equal(values.get(status),'passed');
    assert.equal(values.get('cmi.interactions.0.result'),'correct');
    first.finish();
    const resumed = start(data,values);
    assert.equal(resumed.store.getItem(key),answer);
    resumed.finish();
    assert.equal(values.get(status),'passed');
  }
  console.log(version,mode,'2 units, ownership, failure, pass, save, resume and finish verified');
}
