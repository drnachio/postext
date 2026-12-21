// Replays a Knuth–Plass corpus (bench-layout.ts --kp-dump) in one process
// against the TypeScript breaker and the WebAssembly one, checks that each
// chooses the recorded breaks, and times them on the same calls.
//
//   bun rust/bench/replay.mjs [--proto <breakpoints.js>] <corpus.jsonl> …
//   TS_BREAKPOINTS=/path/to/unbundled/knuthPlass/breakpoints.js node rust/bench/replay.mjs --require …
//
// --proto adds another build of the TypeScript breaker (a candidate change,
// e.g. #780's two-pass looseness) to the comparison.

import { existsSync, readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { loadLineBreaker } from '../crates/wasm/js/linebreak.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const args = process.argv.slice(2);
let proto;
let strict = false;
let shorter = false;
let embedded = false;
let addon = false;
const corpora = [];
for (let i = 0; i < args.length; i++) {
  if (args[i] === '--proto') proto = args[++i];
  else if (args[i] === '--shorter') shorter = true;
  else if (args[i] === '--require') strict = true;
  else if (args[i] === '--embedded') embedded = true;
  else if (args[i] === '--addon') addon = true;
  else corpora.push(args[i]);
}

if (!corpora.length) throw new Error('Pass at least one recorded corpus');
const file = resolve(here, process.env.TS_BREAKPOINTS ?? (process.versions.bun
  ? '../../packages/postext/src/knuthPlass/breakpoints.ts'
  : '../target/replay/knuthPlass/breakpoints.js'));
if (!existsSync(file)) throw new Error('Compile the unbundled reference as in rust/README.md, set TS_BREAKPOINTS or use Bun');
const reference = await import(pathToFileURL(file).href);
const suffix = file.endsWith('.ts') ? 'ts' : 'js';
const compiled = (name) => import(pathToFileURL(resolve(dirname(file), name + '.' + suffix)).href);
const abi = await compiled('wasm/abi');
const { hyphenRulesFor } = await compiled('breakpoints/rules');
const engine = await compiled('wasm/engine');
const wasm = embedded ? undefined : readFileSync(resolve(here, '../target/postext_wasm.opt.wasm'));
const instance = async (backend) => {
  engine.setEnginePreference(backend);
  const loaded = await engine.ensureWasmInstance();
  if (engine.activeEngineKind() !== backend) throw new Error('Backend unavailable: ' + backend);
  return loaded;
};
const web = embedded ? await instance('wasm') : undefined;
const impls = {
  'ts': reference.computeBreakpointsTs,
  ...(proto ? { 'ts two-pass': (await import(pathToFileURL(resolve(proto)).href)).computeBreakpoints } : {}),
  'wasm single': web ? abi.wasmBreaker(web, true) : await loadLineBreaker(wasm, { abi, single: true }),
  'wasm two-pass': web ? abi.wasmBreaker(web) : await loadLineBreaker(wasm, { abi }),
  ...(addon ? { addon: abi.wasmBreaker(await instance('native')) } : {}),
};

/** A recorded call back as the TypeScript breaker takes it. */
function revive(line) {
  const { items, options, breaks, edges, text, hyphens } = JSON.parse(line);
  const kp = items.map(([kind, width, stretch, shrink, penalty, flags, chars, postWidth, postChars, postShift], i) => {
    const sourceIndex = flags & 8 ? 0 : -1;
    if (kind === 0) return { type: 'box', width, sourceIndex, chars, text: text?.[i] ?? undefined, ...(flags & 4 ? { noTracking: true } : {}), ...(flags & 16 ? { stretch } : {}) };
    if (kind === 1) return { type: 'glue', width, stretch, shrink, sourceIndex, breakDemerits: penalty };
    return { type: 'penalty', width, penalty, flagged: !!(flags & 1), separates: !!(flags & 32), ...(flags & 2 ? { zoned: true } : {}), sourceIndex, chars, postWidth, postChars, postShift };
  });
  if (options.stacks?.demerits > 0) {
    if (!Array.isArray(text) || text.length !== items.length || !Array.isArray(edges)) {
      throw new Error('Missing line edges for stacks, record this corpus again');
    }
    const packed = new Uint32Array(9 * (items.length + 1));
    abi.writeEdges(packed, 0, items.length, new reference.LineEdges(kp, options.stacks.minChars), new Map(), new Map());
    if (!same(packed, edges)) throw new Error('The reconstructed line edges differ from the recording');
  }
  const h = hyphenRulesFor(kp, options, false);
  if (hyphens || h.ladderCost || h.lastWordCost || h.extraHyphen) {
    if (!same([h.ladderRun, h.ladderCost, h.lastWordCost, h.extraHyphen], hyphens ?? [])) {
      throw new Error('Missing or inconsistent hyphen rules, record this corpus again');
    }
  }
  const { widths, ...rest } = options;
  const last = widths.length - 1;
  return { items: kp, options: { ...rest, lineWidth: (l) => widths[Math.min(l, last)] }, breaks };
}

const same = (a, b) => a.length === b.length && a.every((v, i) => v === b[i]);

// Time the JS boundary as well as the solver. Rotate the first backend
// on every sweep, check every decision and exclude corpus decoding.
function shorterSweep(path, rows) {
  const calls = rows.filter(c => c.options.looseness < 0);
  if (!calls.length) throw new Error('No shorter settings in ' + path);
  const runners = Object.entries(impls);
  const samples = Object.fromEntries(runners.map(([k]) => [k, []]));
  for (let round = 0; round < 106; round++) {
    for (let j = 0; j < runners.length; j++) {
      const [name, fn] = runners[(round + j) % runners.length];
      const start = performance.now();
      for (let i = 0; i < calls.length; i++) {
        const c = calls[i];
        if (!same(fn(c.items, c.options), c.breaks)) throw new Error(name + ' shorter call ' + i + ' changed');
      }
      const elapsed = performance.now() - start;
      if (round >= 5) samples[name].push(+elapsed.toFixed(6));
    }
  }
  console.log(JSON.stringify({ calls: calls.length, times: samples }));
}

for (const path of corpora) {
  const calls = readFileSync(path, 'utf8').split('\n').filter(Boolean).map(revive);
  if (strict && calls.length === 0) throw new Error('No recorded calls in ' + path);
  if (shorter) {
    shorterSweep(path, calls);
    continue;
  }
  const results = {};
  for (const [name, fn] of Object.entries(impls)) {
    const times = [];
    let out;
    for (let round = 0; round < 2; round++) {
      const t0 = performance.now();
      out = calls.map((c) => fn(c.items, c.options));
      times.push(performance.now() - t0);
    }
    results[name] = out;
    const differ = out.filter((b, i) => !same(b, calls[i].breaks)).length;
    if (strict && differ && ['ts', 'wasm two-pass', 'addon'].includes(name)) process.exitCode = 1;
    console.log(`${path.split('/').pop()} ${name.padEnd(14)} first ${times[0].toFixed(0).padStart(6)} ms, warm ${times[1].toFixed(0).padStart(6)} ms; differ from recorded: ${differ}/${calls.length}`);
  }
  if (results['ts two-pass']) {
    const d = results['ts two-pass'].filter((b, i) => !same(b, results['wasm two-pass'][i])).length;
    console.log(`  ts two-pass vs wasm two-pass: ${d} calls differ`);
  }
}
