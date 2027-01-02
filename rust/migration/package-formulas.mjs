// Start with either public entry from the installed tarball. Never let a
// file URL hide an eager browser fetch or an accidental writer download.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { Worker, isMainThread } from 'node:worker_threads';

const browser = process.argv.includes('--browser');
const assets = [];
const retry = browser && isMainThread;
let offline = retry;
if (browser) globalThis.process = undefined;
globalThis.fetch = async url => {
  assert.ok(browser, 'unexpected network call in Node');
  const path = fileURLToPath(url);
  assert.match(path, /[/\\]postext\.wasm$/);
  assets.push(path);
  if (offline) return new Response('unavailable', { status: 503 });
  return new Response(readFileSync(path), { headers: { 'Content-Type': 'application/wasm' } });
};

// The browser Word entry initializes the layout module on import because
// a synchronous review call can be the first operation. Start with that
// entry in a worker and test a failed load through the root in the page.
if (retry) {
  const page = await import('postext');
  assert.equal(assets.length, 0);
  let ready = false;
  page.onMathReady(() => { ready = true; });
  const starts = await Promise.allSettled([page.initMathEngine(), page.initMathEngine()]);
  for (const result of starts) {
    assert.equal(result.status, 'rejected');
    assert.match(result.reason.message, /503/);
  }
  assert.equal(page.isMathReady(), false);
  assert.equal(ready, false);
  assert.equal(assets.length, 1);
  offline = false;
  await page.initMathEngine();
  assert.equal(ready, true);
  await page.initLineBreaker();
  assert.equal(assets.length, 2);
}

const word = await import('postext/word');
assert.equal(word.isTexToOmmlReady(), false);
assert.equal(word.texToOmml('x', false), null);
const custom = { document: { convert(source, { display, end }) {
  assert.equal(display, true);
  assert.equal(end, 20);
  return { kind: 'mi', childNodes: [{ kind: 'text', childNodes: [], getText: () => 'custom-' + source }] };
} } };
word.setTexToOmmlConverter(custom);
assert.ok(word.isTexToOmmlReady());
assert.match(word.texToOmml('a', true), /custom-a/);
await word.initTexToOmml();
assert.match(word.texToOmml('b', true), /custom-b/);
word.setTexToOmmlConverter(null);

const api = await import('postext');
assert.equal(api.isMathReady(), retry);
if (!retry) {
  assert.equal(api.texToMathML('x', false), null);
  assert.equal(api.mathMLOf('x', false), null);
  const cancel = api.onMathReady(() => assert.fail('listener removed before initialization'));
  cancel();
}
const expected = browser ? (retry ? 2 : 1) : 0;
assert.equal(assets.length, expected);
let callbacks = 0;
api.onMathReady(() => callbacks++);
const starting = word.initTexToOmml();
word.setTexToOmmlConverter(custom);
await Promise.all([starting, api.initMathEngine(), api.initMathEngine()]);
assert.match(word.texToOmml('c', true), /custom-c/);
assert.equal(callbacks, 1);
api.onMathReady(() => callbacks++);
assert.equal(callbacks, 2);
assert.ok(api.isMathReady());
word.setTexToOmmlConverter(null);
assert.equal(word.texToOmml('x', false), null);
await Promise.all([word.initTexToOmml(), word.initTexToOmml()]);
assert.ok(word.isTexToOmmlReady());

const tex = String.raw`\frac{x}{y}`;
const initial = api.renderMath(tex, false, 24);
assert.ok(initial.paths.length > 2);
assert.equal(api.renderMath(tex, false, 24), initial);
// An ordinary inline fraction keeps its ink when the column changes.
assert.equal(api.renderMath(tex, false, 24, { containerWidthPx: 220 }), initial);
assert.equal(api.renderMath(tex, false, 24), initial);
// A numbered environment inside an inline request still needs the
// actual measure. Exercise the entry point loaded by this worker too.
for (const width of [480, 640, 480]) {
  const equation = String.raw`\begin{equation}x\tag{A}\end{equation}`;
  const draw = () => api.renderMath(equation, false, 16, { containerWidthPx: width, lineBoxPx: 20 });
  const shown = draw();
  assert.equal(shown.widthPx, width);
  assert.equal(draw(), shown);
}
assert.ok(api.renderMath(tex, false, 24, { lineBoxPx: 8 }).heightPx <= 8.00001);
const ink = api.renderMath(tex, false, 24, { color: '#283747' });
assert.equal(ink.paths, initial.paths);
assert.match(ink.svg, /^<svg color="#283747" /);
assert.doesNotMatch(initial.svg, /#283747/);
assert.equal(api.renderMath(tex, false, 24, { color: 'x" onload="bad' }), initial);
api.clearMathCache();
assert.notEqual(api.renderMath(tex, false, 24), initial);

const label = String.raw`x+\text{ecuación}\tag{5}`;
for (const width of [400, 270, 400]) {
  const shown = api.renderMath(label, true, 16, { containerWidthPx: width });
  assert.equal(shown.widthPx, width);
  const position = shown.svg.indexOf('ó</text>');
  assert.ok(position > 0);
  assert.equal(shown.svg.slice(0, position).split('<path ').length - 1, shown.fallbackText[0].beforePath);
}
const saved = api.mathMLOf(label, true);
assert.equal(api.mathMLOf(label, true), saved);
assert.deepEqual(saved.labels, ['(5)']);
assert.ok(saved.mathml.includes(label));
api.clearMathMLCache();
assert.notEqual(api.mathMLOf(label, true), saved);

const bad = String.raw`\frac{<a&}`;
assert.ok(api.renderMath(bad, false, 16).error);
assert.match(api.texToMathML(bad, false).mathml, /<merror>.*&lt;a&amp;/);
assert.deepEqual(api.texToMathML('\\xyzzy', true).unknownMacros, ['\\xyzzy']);
assert.deepEqual(api.renderMath('', false, 16).paths, []);
for (const input of [label, bad, '\\xyzzy']) assert.equal(word.texToOmml(input, true), null);
const raw = word.texToOmml(tex, false);
assert.match(raw, /^<m:oMath><m:f>/);
assert.doesNotMatch(raw, /w:rPr/);
const styled = word.texToOmml(tex, true, { font: 'A & "B"', size: 31 });
assert.match(styled, /^<m:oMathPara><m:oMath>/);
assert.match(styled, /w:ascii="A &amp; &quot;B&quot;"/);
assert.match(styled, /<w:sz w:val="31"\/><w:szCs w:val="31"\/>/);
assert.equal(word.texToOmml('x', true, { size: 65536 }), null);
word.setTexToOmmlConverter(null);
await word.initTexToOmml();
assert.equal(word.texToOmml(tex, false), raw);
assert.equal(assets.length, expected);

if (isMainThread) {
  const worker = new Worker(new URL(import.meta.url), { argv: browser ? ['--browser'] : [] });
  await new Promise((resolve, reject) => {
    worker.once('error', reject);
    worker.once('exit', code => code === 0 ? resolve() : reject(new Error('formula worker failed')));
  });
  console.log('standalone formulas', browser ? 'browser conditions' : 'Node', 'entry and worker passed');
}
