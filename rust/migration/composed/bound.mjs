// A second, explicitly substituted-font control. Preserve the original
// inputs byte for byte and never replace a missing-family trace in place.
import { readFileSync, mkdirSync, writeFileSync, appendFileSync } from 'node:fs';
import { join } from 'node:path';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
import { strict as assert } from 'node:assert';
import { createHash } from 'node:crypto';
import { projectLayout } from './layout-view.mjs';

const root = new URL('../../../',import.meta.url);
const resolve = createRequire(new URL('packages/postext-idml/package.json',root)).resolve;
const load = name => import(pathToFileURL(resolve(name)).href);
const hash = data => createHash('sha256').update(data).digest('hex');
const p = await load('postext');
const shaping = await load('postext/shaping');
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
const [dir,out] = process.argv.slice(2);
const src = readFileSync(join(dir,'inputs.ndjson'));
const pinned = readFileSync(new URL('../baseline/composed/traces.sha256',import.meta.url),'utf8');
assert.equal(hash(src),pinned.split('\n').find(row => row.endsWith(' inputs.ndjson')).split(' ')[0]);

const missing = new Set();
const families = JSON.parse(readFileSync(new URL('bound-families.json',import.meta.url)));
const faces = {};
await shaping.measureWithFontFiles({onUnmeasuredFont: font=>missing.add(font)});
for (const [prefix,labels] of [['EBGaramond',['EB Garamond',...families]],['OpenSans',['Open Sans']]]) {
  for (const suffix of ['400','400i','700','700i',...(prefix==='OpenSans'?['600']:[])]) {
    const file = prefix+'-'+suffix+'.ttf';
    const data = readFileSync(new URL('packages/postext-cli/fonts/'+file,root));
    faces[file] = {sha256:hash(data),labels};
    for (const label of labels) {
      shaping.noteMeasuredFace(label,parseInt(suffix),suffix.endsWith('i')?'italic':'normal',data);
    }
  }
}
mkdirSync(out);
const assets = name => join(out,name);
writeFileSync(assets('aliases.json'),JSON.stringify(faces)+'\n');
if (process.argv.includes('--objects')) {
  const { run } = await import('./objects.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--axes')) {
  const { run } = await import('./axes.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--figures')) {
  const { run } = await import('./figures.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--columns')) {
  const { run } = await import('./columns.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--caps')) {
  const { run } = await import('./caps.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--swatch')) {
  const { run } = await import('./swatch.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--insets')) {
  const { run } = await import('./insets.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--spreads')) {
  const { run } = await import('./spreads.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--groupbox')) {
  const { run } = await import('./groupbox.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--stacks')) {
  const { run } = await import('./stacks.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--stackflow')) {
  const { run } = await import('./stackflow.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--templateflow')) {
  const { run } = await import('./templateflow.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--scalars')) {
  const { run } = await import('./scalars.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--greedy')) {
  const { run } = await import('./greedy.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--framelists')) {
  const { run } = await import('./framelists.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--tasks')) {
  const { run } = await import('./tasks.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--listflow')) {
  const { run } = await import('./listflow.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--modular')) {
  const { run } = await import('./modular.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--cells')) {
  const { run } = await import('./cells.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--cards')) {
  const { run } = await import('./cards.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--foldflow')) {
  const { run } = await import('./foldflow.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--pagemarks')) {
  const { run } = await import('./pagemarks.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--terminal')) {
  const { run } = await import('./terminal.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--refit')) {
  const { run } = await import('./refit.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--inherit')) {
  const { run } = await import('./inherit.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--contents')) {
  const { run } = await import('./contents.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--links')) {
  const { run } = await import('./links.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--sideways')) {
  const { run } = await import('./sideways.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--exclusions')) {
  const { run } = await import('./exclusions.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--labels') || process.argv.includes('--catalog')) {
  const { run } = await import('./labels.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--peers') || process.argv.includes('--tall')) {
  const { run } = await import('./peers.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--pictures')) {
  const { run } = await import('./pictures.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--obstructed')) {
  const { run } = await import('./obstructed.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--ribbons')) {
  const { run } = await import('./ribbons.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--autosize')) {
  const { run } = await import('./autosize.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--ribbonfit')) {
  const { run } = await import('./ribbonfit.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--initials')) {
  const { run } = await import('./initials.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--sinks')) {
  const { run } = await import('./sinks.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--symbols')) {
  const { run } = await import('./symbols.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--threadwrap')) {
  const { run } = await import('./threadwrap.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--splitwrap')) {
  const { run } = await import('./splitwrap.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--journal')) {
  const { run } = await import('./journal.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--storyend')) {
  const { run } = await import('./storyend.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--snakes')) {
  const { run } = await import('./snakes.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--aligned')) {
  const { run } = await import('./aligned.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--spacing')) {
  const { run } = await import('./spacing.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--jumps')) {
  const { run } = await import('./jumps.mjs');
  run(p,src,assets);
} else if (process.argv.includes('--notes')) {
  const { run } = await import('./sheet-notes.mjs');
  run(p,src,assets);
} else {
  const absent = {};
  for (const line of src.toString().split('\n')) {
    if (!line) continue;
    const {key,config,markdown,resources} = JSON.parse(line);
    missing.clear();
    const doc = p.buildDocument({markdown,resources},config);
    const layout = projectLayout(p,doc);
    absent[key] = [...missing].sort();
    appendFileSync(assets('expected.ndjson'),JSON.stringify({key,layout})+'\n');
  }
  writeFileSync(assets('missing.json'),JSON.stringify(absent)+'\n');
  console.log(p.activeEngineKind(),Object.keys(absent).length,'cases,',Object.values(absent).filter(v=>v.length).length,'with unregistered faces');
}
