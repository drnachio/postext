// Compare the actual public paragraph functions in two *installed* packages.
// No checkout aliases, bundled test fonts, private shaper mocks or legacy
// selectors. For how to collect the calls, see PARAGRAPHS.md.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { closeSync, openSync, readFileSync, readdirSync, writeFileSync, writeSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const [calls, reference, candidate, output, reviewed] = process.argv.slice(2);
if (!output || !process.env.POSTEXT_NAMED_FONTS) {
  throw Error('Set POSTEXT_NAMED_FONTS. Usage: public-paragraphs.mjs CALLS PACKAGE_1 PACKAGE_2 NEW_PREFIX [REVIEW.json]');
}
const read = file => JSON.parse(readFileSync(file, 'utf8'));
const hash = data => createHash('sha256').update(data).digest('hex');
const digest = value => hash(JSON.stringify(value));
// Preserve the unmodified answers in the detail file. The signed-off
// summary needs to be independent of host object order and subpixel noise.
function stable(v) {
  if (typeof v === 'number') {
    assert.ok(Number.isFinite(v));
    return Math.round(v * 1e6) / 1e6;
  }
  if (Array.isArray(v)) return v.map(stable);
  if (!v || typeof v !== 'object') return v;
  return Object.fromEntries(Object.keys(v).sort().map(key => [key, stable(v[key])]));
}
const signature = v => digest(stable(v));
const files = readdirSync(calls).filter(f => f.endsWith('.test.ts.json')).sort();
assert.equal(files.length, 61, 'incomplete paragraph capture');
const root = new URL('../../packages/postext-cli/fonts/', import.meta.url);
const fonts = [];
const faces = ['EB Garamond', 'Noto Serif JP', 'Noto Naskh Arabic', 'Noto Serif SC'];
for (const family of faces) {
  for (const weight of [400, 700]) {
    for (const style of ['normal', 'italic']) {
      const file = family === 'EB Garamond'
        ? new URL('EBGaramond-' + weight + (style === 'italic' ? 'i' : '') + '.ttf', root)
        : join(process.env.POSTEXT_NAMED_FONTS, family.toLowerCase().replaceAll(' ', '-'), weight + '-normal.ttf');
      fonts.push({ family, weight, style, bytes: readFileSync(file) });
    }
  }
}

async function open(folder, version) {
  const pkg = read(join(folder, 'package.json'));
  assert.equal(pkg.name, 'postext');
  assert.equal(pkg.version, version);
  const load = name => import(pathToFileURL(resolve(folder, 'dist', name + '.js')));
  const api = await load('index');
  const shape = await load('shaping/index');
  await api.initLineBreaker();
  await shape.measureWithFontFiles({ onUnmeasuredFont: f => { throw Error('Unmeasured face ' + f); } });
  for (const { family, weight, style, bytes } of fonts) {
    assert.ok(shape.noteMeasuredFace(family, weight, style, Buffer.from(bytes)), family);
  }
  return api;
}

process.env.POSTEXT_ENGINE = 'wasm';
const old = await open(reference, '1.149.1');
const current = await open(candidate, '2.0.0');
assert.notEqual(old, current);

function run(api, op, original, state) {
  const args = structuredClone(original);
  api.setMeasureLanguage(state.language);
  api.setHyphenationLocale(state.language || 'en-US');
  api.setCjkComposition(structuredClone(state.cjkComposition));
  api.setCjkLineBreak(state.cjkLineBreak);
  const at = op === 'measureBlock' ? 4 : 7;
  args[at] = { direction: state.direction, writingMode: state.writingMode, ...args[at] };
  return api[op](...args);
}

function equal(a, b) {
  if (typeof a === 'number' && typeof b === 'number') return Math.abs(a - b) < 1e-6;
  if (a === b) return true;
  if (!a || !b || typeof a !== 'object' || typeof b !== 'object' || Array.isArray(a) !== Array.isArray(b)) return false;
  if (Array.isArray(a) && a.length !== b.length) return false;
  for (const key of Object.keys(a)) if (!equal(a[key], b[key])) return false;
  for (const key of Object.keys(b)) if (a[key] === undefined && b[key] !== undefined) return false;
  return true;
}

// The original comparison stays in the report. This additional 1.x call
// isolates #2849: ignore an edge soft hyphen for shaping, but keep the
// existing rule against adding dictionary points to an authored word (#700).
function edgeControl(op, args, state, after) {
  const stripped = structuredClone(args);
  const clear = t => t.replace(/(?<![\p{L}\p{N}\p{M}])\u00ad|\u00ad(?![\p{L}\p{N}\p{M}])/gu, '');
  if (typeof stripped[0] === 'string') stripped[0] = clear(stripped[0]);
  else for (const span of stripped[0]) span.text = clear(span.text);
  assert.notDeepEqual(stripped, args);
  const unrestricted = run(current, op, stripped, state);
  const exceptions = ['Alice', 'alice'];
  old.setHyphenationRules({ exceptions });
  current.setHyphenationRules({ exceptions });
  try {
    assert.ok(equal(run(old, op, stripped, state), after), 'the edge control does not explain the difference');
    assert.ok(equal(run(current, op, stripped, state), after), 'the edge control changed the 2.0 result');
  } finally {
    old.setHyphenationRules();
    current.setHyphenationRules();
  }
  return !equal(unrestricted, after);
}

// The only permitted added fields for #2850 are these two flags on a
// previously unreported overwide CJK line containing the protected amount.
function flagsOnly(before, after, width) {
  const clean = structuredClone(after);
  let count = 0;
  for (const [i, line] of clean.lines.entries()) {
    if (!line.numberOverflow || !line.wordOverflow || !line.cjkComposed
        || line.bbox.x + line.bbox.width <= width + 1e-8 || !/\p{Nd}/u.test(line.text)
        || before.lines[i]?.numberOverflow || before.lines[i]?.wordOverflow) continue;
    delete line.wordOverflow;
    delete line.numberOverflow;
    count++;
  }
  return count > 0 && equal(before, clean);
}

const seen = new Set();
// The checkout can switch off script inheritance inside a book. Neither
// standalone public API exposes that private switch. Keep all source cases,
// and count their projections separately at the package boundary.
const projected = new Set();
const supplemental = [];
const source = { captured: 0, privateScriptOff: 0 };
const kept = { calls: 0, sameAddresses: 0 };
const totals = { lines: 0, vertical: 0 };

// A word space can disappear at a line edge. A generated hyphen is
// the only visible glyph allowed to disappear from a word.
const reading = block => block.lines.map(l =>
  l.hyphenated && !l.hardHyphen ? l.text.replace(/-$/, '') : l.text).join('').replaceAll(' ', '');
const textOf = result => result.lines.map(l => l.text);
const measures = result => result.lines.map(({ segments, ...line }) => line);

// Changing the language on both packages exercises 1.x's alternate
// shaping path (#770). Keep its defaults and the original run intact.
// Accept this diagnosis only if changing language leaves 2.0 invariant.
function explicitLanguage(op, args, state, after, width) {
  if (state.language || state.writingMode === 'vertical-rl') return;
  const en = { ...state, language: 'en-US' };
  const alternate = run(old, op, args, en);
  const match = equal(alternate, after);
  if (!match && !flagsOnly(alternate, after, width)) return;
  if (!equal(run(current, op, args, en), after)) return;
  return match ? 'explicitLanguage' : 'explicitLanguageAndOverflow';
}

function compareKept(op, args, state, before, after) {
  assert.ok(before.breaks && after.breaks);
  assert.equal(before.lines.length, 1);
  assert.equal(after.lines.length, 1);
  for (const shift of [0, 3, -3, -5, -16]) {
    const changed = structuredClone(args);
    const i = op === 'measureBlock' ? 2 : 5;
    changed[i] += shift;
    changed[i + 2] = { ...changed[i + 2], keepBreaks: before.breaks };
    const a = run(old, op, changed, state);
    const b = run(current, op, changed, state);
    assert.deepEqual(textOf(b), textOf(a));
    kept.calls++;
    if (equal(b.breaks, before.breaks)) kept.sameAddresses++;
  }
}

// The initial projection used a Latin face for Hangul and Hebrew. Keep
// its missing-glyph controls and separately shape all of those calls in
// fonts covering the actual letters.
async function coveringFaces() {
  const cases = [];
  for (const family of ['Noto Serif KR', 'Libertinus Serif']) {
    const directory = join(process.env.POSTEXT_NAMED_FONTS, 'public', family.toLowerCase().replaceAll(' ', '-'));
    for (const weight of [400, 700]) for (const style of ['normal', 'italic']) {
      const file = weight + '-' + (family === 'Noto Serif KR' ? 'normal' : style) + '.ttf';
      const bytes = readFileSync(join(directory, file));
      fonts.push({ family, weight, style, bytes });
      for (const pkg of [reference, candidate]) {
        const shape = await import(pathToFileURL(resolve(pkg, 'dist/shaping/index.js')));
        assert.ok(shape.noteMeasuredFace(family, weight, style, Buffer.from(bytes)));
      }
    }
  }
  for (const { file, op, args, s, face, id } of supplemental) {
    const before = run(old, op, args, s);
    const after = run(current, op, args, s);
    assert.deepEqual(textOf(before), textOf(after));
    assert.ok(equal(measures(before), measures(after)));
    assert.deepEqual(before.breaks, after.breaks);
    cases.push({ file, face, id, key: digest([op, args, s]),
      equal: equal(before, after), before: signature(before), after: signature(after) });
  }
  return cases;
}

const categories = {};
const bySuite = {};
const skipped = [];
const changes = [];
let dictionaryEffects = 0;
const detail = openSync(output + '.ndjson', 'wx');
try {
  for (const file of files) {
    const suite = bySuite[file] = { calls: 0, equal: 0, differentLines: 0 };
    for (const [id, op, args, s] of read(join(calls, file))) {
      assert.ok(op === 'measureBlock' || op === 'measureRichBlock');
      source.captured++;
      const plain = op === 'measureBlock';
      const text = plain ? args[0] : args[0].map(r => r.text).join('');
      // Map mock CSS families to identical registered bytes, preserving
      // sizes and styles. Private callback placeholders have no CSS size.
      const face = /[\u0600-\u06ff]/u.test(text) ? 'Noto Naskh Arabic'
        : /[\u3000-\u9FFF\uFF00-\uFFEF]/u.test(text)
          ? (s.language?.startsWith('zh') ? 'Noto Serif SC' : 'Noto Serif JP') : 'EB Garamond';
      const n = plain ? 1 : 4;
      if (args.slice(1, n + 1).some(f => !f.includes('px '))) {
        skipped.push(digest([file, id, op, args, s]));
        continue;
      }
      for (let i = 1; i <= n; i++) args[i] = args[i].replace(/px .*/, 'px "' + face + '"');
      const face2 = /[\uac00-\ud7ff]/u.test(text) ? 'Noto Serif KR'
        : /[\u0590-\u05ff]/u.test(text) ? 'Libertinus Serif' : undefined;
      if (face2) {
        const extra = structuredClone(args);
        for (let i = 1; i <= n; i++) extra[i] = extra[i].replace(/px .*/, 'px "' + face2 + '"');
        supplemental.push({ face: face2, op, args: extra, s, id, file });
      }
      const k = digest([op, args, s]);
      if (seen.has(k)) continue;
      seen.add(k);
      const { script, ...publicState } = s;
      if (!script) source.privateScriptOff++;
      projected.add(digest([op, args, publicState]));
      const before = run(old, op, args, s);
      const after = run(current, op, args, s);
      suite.calls++;
      totals.lines += after.lines.length;
      assert.equal(reading(before), reading(after), k + ' lost or inserted visible text');
      if (file === 'vertical-measurePaint.test.ts.json') {
        for (const l of after.lines) {
          if (l.cjkComposed || l.justifiedSpaceRatio != null || !l.segments?.length) continue;
          const sum = l.segments.reduce((total, segment) => total + segment.width, 0);
          assert.ok(equal(l.bbox.width, sum), k + ' inconsistent vertical advances');
          totals.vertical++;
        }
      }
      if (equal(before, after)) {
        suite.equal++;
        continue;
      }
      const different = !equal(before.lines.map(l => l.text), after.lines.map(l => l.text));
      if (different) suite.differentLines++;
      let cause;
      if (file === 'hyphenation-softHyphenEdges.test.ts.json') {
        if (edgeControl(op, args, s, after)) dictionaryEffects++;
        cause = 'edgeSoftHyphen';
      } else if (flagsOnly(before, after, args[n + 1])) {
        cause = 'numberOverflow';
      } else {
        cause = explicitLanguage(op, args, s, after, args[n + 1]);
        if (cause === undefined) {
          if (!equal(before.breaks, after.breaks)) {
            compareKept(op, args, s, before, after);
            cause = 'breakAddresses';
          } else if (different) {
            cause = 'verticalTail';
          } else if (equal(measures(before), measures(after))) {
            cause = 'segments';
          } else {
            cause = 'geometry';
          }
        }
      }
      const group = categories[cause] ??= { calls: 0, differentLines: 0 };
      group.calls++;
      if (different) group.differentLines++;
      writeSync(detail, JSON.stringify({ file, id, k, op, args, s, before, after, cause }) + '\n');
      changes.push([k, cause, signature(before), signature(after)]);
    }
    console.log(file, suite.calls, suite.calls - suite.equal, changes.length, seen.size);
  }
} finally {
  closeSync(detail);
}
const additionalFaces = await coveringFaces();
const { checkAdvances, checkLongRuns } = await import('./paragraph-evidence.mjs');
const advances = checkAdvances(output + '.ndjson');
const longRuns = checkLongRuns(old, current);
const report = {
  versions: ['1.149.1', '2.0.0'],
  fonts: fonts.map(({ bytes, ...spec }) => ({ ...spec, sha256: hash(bytes) })),
  source, projectedInputs: projected.size,
  calls: seen.size, equal: seen.size - changes.length, differences: changes.length,
  casesSha256: digest([...seen].sort()), changesSha256: digest(changes),
  totals, kept, additionalFaces, dictionaryEffects, advances, longRuns,
  skipped: skipped.length, skippedSha256: digest(skipped.sort()), categories, bySuite,
};
writeFileSync(output + '.json', JSON.stringify(report, null, 2) + '\n', { flag: 'wx' });
console.log({ calls: report.calls, equal: report.equal, categories });
if (reviewed) assert.deepEqual(report, read(reviewed), 'Inspect the changed calls before reviewing a new result');
