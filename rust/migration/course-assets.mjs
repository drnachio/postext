// Maintenance only. Extract existing browser playback assets, never author
// them in two languages. Cargo needs neither JS nor the TypeScript build.
import { readFileSync, mkdirSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
import { strict as assert } from 'node:assert';
import { scormWords, PLAYER_SCRIPT, SCORM_EXERCISE_SCRIPT } from '../../packages/postext-scorm/dist/index.js';
const require = createRequire(new URL('../../packages/postext-scorm/package.json', import.meta.url));
const p=await import(pathToFileURL(require.resolve('postext')).href);
const {unzipSync}=require('fflate');
const archive=unzipSync(readFileSync(process.argv[2]));
const folder=new URL('../crates/engine/data/course/',import.meta.url);
const check=!process.argv.includes('--write');
if(!check)mkdirSync(folder,{recursive:true});
function emit(name,bytes) {
  const dst=new URL(name,folder);
  if(check)assert.ok(readFileSync(dst).equals(Buffer.from(bytes)),name+' changed');
  else writeFileSync(dst,bytes);
}
const src=name=>readFileSync(new URL('../../packages/postext-scorm/src/'+name+'.ts',import.meta.url),'utf8');
assert.equal(Buffer.from(archive['player/player.js']).toString(),PLAYER_SCRIPT);
assert.equal(Buffer.from(archive['content/scripts/exercises.js']).toString(),SCORM_EXERCISE_SCRIPT);
emit('player.js',PLAYER_SCRIPT);
emit('player.css',archive['player/player.css']);
emit('exercises.js',SCORM_EXERCISE_SCRIPT);
const packed=src('schemas').match(/const PACKED = "([^"]+)"/);
assert.ok(packed);
emit('schemas.deflate',Buffer.from(packed[1],'base64'));
const tags=new Set();
for(const name of ['player','latinWords','indicWords','seaWords']) {
  const rows=src(name).split(name==='player'?'const WORDS:':'const ROWS:')[1].split('\n};')[0];
  for(const entry of rows.matchAll(/^  '?([a-z-]+)'?: /gm))tags.add(entry[1]);
}
assert.ok(tags.has('en')&&tags.has('sr-latn')&&tags.has('ja')&&tags.has('th')&&tags.size>40);
const labels={};
for(const tag of Array.from(tags).sort()) {
  const w=p.exerciseWords(tag);
  const exercise={};
  for(const key of ['exercise','trueFalse','check','showSolution','hideSolution','reset','correct','wrong','hint','blank','score','checkLeft','noChecksLeft','resetLeft'])exercise[key]=w[key];
  labels[tag]={player:scormWords(tag),exercise,across:w.across,down:w.down,solutions:w.solutions};
}
emit('labels.json',JSON.stringify(labels,null,2)+'\n');
console.log(tags.size+' locales, '+(check?'verified':'written'));
