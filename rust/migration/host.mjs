// The pre-migration public Node API. No DOM, Skia or browser in this experiment.
// POSTEXT_ENGINE=wasm node rust/migration/host.mjs 100 101
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
import { strict as assert } from 'node:assert';
const require = createRequire(new URL('../../packages/postext-cli/package.json', import.meta.url));
const load = name => import(pathToFileURL(require.resolve(name)).href);
const pages = Number(process.argv[2] ?? 100);
const iterations = Number(process.argv[3] ?? 101);
const math = process.argv.includes('--math');
const backend = process.env.POSTEXT_ENGINE;
assert(['native', 'wasm'].includes(backend));
assert(Number.isSafeInteger(pages) && pages > 1 && Number.isSafeInteger(iterations) && iterations > 0);
const bytes = readFileSync(new URL('../../packages/postext-cli/fonts/EBGaramond-400.ttf', import.meta.url));
const sans = readFileSync(new URL('../../packages/postext-cli/fonts/OpenSans-600.ttf', import.meta.url));
const samples = {};
const now = () => performance.now();
function time(name, run) {
  const start = now();
  const result = run();
  (samples[name] ??= []).push(now() - start);
  return result;
}
const init = now();
const p = await load('postext');
const shaping = await load('postext/shaping');
const engine = p.activeEngineKind();
assert.equal(engine, backend, 'requested backend unavailable, refusing fallback');
const missing = new Set();
await shaping.measureWithFontFiles({ onUnmeasuredFont: font => missing.add(font) });
shaping.noteMeasuredFace('EB Garamond', 400, 'normal', bytes);
shaping.noteMeasuredFace('Open Sans', 600, 'normal', sans);
if (math) await p.initMathEngine();
samples.init = [now() - init];
const config = {
  layout: { layoutType: 'single' },
  bodyText: { fontFamily: 'EB Garamond', hyphenation: { enabled: false } },
};
function book(n) {
  return Array.from({length: n}, (_, i) =>
    `Page ${i + 1}. The text of a short paragraph, measured from the supplied font.\n\nOne word changes here.`
  ).join('\n\n:::pagebreak\n\n');
}
const original = book(pages);
const source = math ? original.replaceAll('One word changes here.', 'The rule $x^2 + 1$ is used here.') : original;
const page = Math.floor(pages * 0.75);
const start = source.indexOf(math ? '1$' : 'One word', source.indexOf(`Page ${page + 1}. `));
assert(start >= 0);
const changed = source.slice(0, start) + (math ? '2' : 'Two') + source.slice(start + (math ? 1 : 3));
const digest = doc => {
  const h = createHash('sha256');
  let equations = 0;
  for (const b of doc.blocks) {
    for (const l of b.lines) {
      const px = v => Math.round(v * 100);
      h.update(JSON.stringify([b.pageIndex, b.columnIndex, l.text, l.sourceStart, l.sourceEnd,
        px(l.bbox.x), px(l.bbox.y), px(l.bbox.width), px(l.bbox.height), px(l.baseline), !!l.hyphenated]) + '\n');
      if (math) for (const segment of l.segments ?? []) {
        const r = segment.mathRender;
        if (!r) continue;
        equations++;
        h.update(JSON.stringify(['equation', r.tex, px(segment.width), px(r.widthPx), px(r.heightPx),
          px(r.ascentPx), px(r.depthPx)]) + '\n');
      }
    }
  }
  if (math) assert.equal(equations, pages);
  return h.digest('hex');
};
const cache = p.createMeasurementCache();
const tapes = p.createLayoutTapes();
const build = markdown => p.buildDocument({markdown}, config, cache, {tapes});
let result = time('full', () => build(source));
assert.equal(result.pages.length, pages);
const fingerprint = digest(result);
const residentAfterLayout = process.memoryUsage().rss;
const parse = time('parse', () => p.parseMarkdownWithIssues(source));
assert.equal(parse.blocks.length, 3 * pages - 1);
const transferBytes = time('encodePVDT', () => p.encodeCompactVdt(result)).byteLength;
const htmlBytes = Buffer.byteLength(time('html', () => p.renderToHtml(result)));
const issues = time('preflight', () => p.preflightDocument(result)).length;
for (let i = 0; i < iterations; ++i) {
  const markdown = i % 2 === 0 ? changed : source;
  result = time('edit', () => build(markdown));
  assert.equal(result.pages.length, pages);
  const hit = time('hit', () => p.caretAt(result, page, 265, 300));
  assert.equal(hit?.pageIndex, page);
  time('display', () => p.pageDisplayList(result, page));
}
const peakKiB = process.resourceUsage().maxRSS;
const editedHash = digest(result);
if (math && iterations % 2) assert.notEqual(fingerprint, editedHash, 'edit did not update formula content');
const fresh = p.buildDocument({markdown: iterations % 2 ? changed : source}, config);
assert.equal(editedHash, digest(fresh), 'incremental and clean layouts differ');
for (const font of missing) assert.match(font, /^100px (?:serif|monospace)$/, 'unmeasured content');
for (const a of Object.values(samples)) for (let i = 0; i < a.length; i++) a[i] = +a[i].toFixed(6);
console.log(JSON.stringify({version:p.POSTEXT_VERSION, runtime:process.version, backend, pages, iterations,
  ...(math ? {scenario:'math'} : {}), sourceBytes:Buffer.byteLength(source), fontSHA256:createHash('sha256').update(bytes).digest('hex'),
  fingerprint, editedHash, residentAfterLayout, peakKiB, transferBytes, htmlBytes, issues,
  probeFonts:[...missing], samples}));
