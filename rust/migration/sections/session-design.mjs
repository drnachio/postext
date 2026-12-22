// Compare the public page projection before and after the optional design
// query. Supply the original part, contents and section JSONL controls.
import { strict as assert } from 'node:assert';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
const require = createRequire(new URL('../../../packages/postext-cli/package.json', import.meta.url));
const { SessionLibrary } = await import(pathToFileURL(require.resolve('postext/session')));
const [modulePath, addonPath, folder, parts, contents, sections, output, mode, trace] = process.argv.slice(2);
assert.ok(mode, 'supply wasm, addon, font folder, parts, contents, sections, output and --before or a baseline');
const baseline = mode === '--before' ? null : JSON.parse(readFileSync(mode, 'utf8'));
const wasm = await WebAssembly.compile(readFileSync(modulePath));
assert.deepEqual(WebAssembly.Module.imports(wasm), []);
const libraries = { wasm: await SessionLibrary.fromWasm(wasm), addon: new SessionLibrary(require(resolve(addonPath))) };
const raw = path => readFileSync(path, 'utf8').trimEnd().split('\n').map(line => JSON.parse(line));
const sha = bytes => createHash('sha256').update(bytes).digest('hex');
const digest = value => sha(JSON.stringify(value));
const pack = { parts: raw(parts), contents: raw(contents), sections: raw(sections) };
const sources = pack.sections[0].fonts.map(([family, weight, style, hash]) => {
  const italic = style === 'italic';
  const face = family === 'Open Sans' ? 'OpenSans' : family === 'EB Garamond' ? 'EBGaramond' : null;
  const path = face ? 'packages/postext-cli/fonts/' + face + '-' + weight + (italic ? 'i' : '') + '.ttf'
    : join(folder, family.toLowerCase(), weight + '-' + style + '.ttf');
  const bytes = readFileSync(path);
  assert.equal(sha(bytes), hash, path);
  return { bytes, options: { family, weight, italic } };
});
const book = readFileSync('apps/web/public/docs-examples/our-world-before.postext');
const utf8 = s => new TextEncoder().encode(s);
function setup(session, group, row) {
  const edition = group === 'sections';
  for (const { bytes, options } of sources) {
    if (edition || (['EB Garamond', 'Open Sans'].includes(options.family) && options.weight !== 600)) {
      session.registerFont(bytes, options);
    }
  }
  if (edition) {
    const policy = { fontMatching: 'css' };
    if (row.path) return session.open(book, policy);
    return session.openProject([['preset.json', utf8(JSON.stringify(row.manifest))], ['one.md', utf8(row.markdown)]], policy);
  }
  return session.open(row.markdown, { name: 'Rivers', locale: 'en', config: row.config });
}

function measure(run, expected) {
  const samples = [];
  for (let i = -10; i < 201; i++) {
    const start = performance.now();
    const next = run();
    const elapsed = performance.now() - start;
    if (i >= 0) samples.push(elapsed);
    assert.deepEqual(next, expected);
  }
  samples.sort((a, b) => a - b);
  return { count: samples.length, bytes: Buffer.byteLength(JSON.stringify(expected)),
    ms: [0.50, 0.95, 0.99].map(q => samples[Math.ceil(q * samples.length) - 1]) };
}

const controls = {}, times = {}, projection = [];
const timed = new Set(['parts/custom', 'contents/band', 'sections/our-world']);
for (const [group, corpus] of Object.entries(pack)) {
  const pages = [];
  let sheets = 0;
  let rejected = 0;
  const original = corpus.map(({ms, times, ...rest}) => rest);
  for (const row of corpus) {
    const key = group + '/' + (row.key ?? row.name);
    const results = [];
    for (const [host, lib] of Object.entries(libraries)) {
      const session = lib.session();
      try {
        if (key === 'parts/columns') {
          assert.throws(() => setup(session, group, row), /unknown page layout triple/);
          if (host === 'wasm') rejected++;
          continue;
        }
        setup(session, group, row);
        const summary = session.compose();
        const detailed = Array.from({ length: summary.pages }, (_, page) => session.page(page, true));
        const lean = detailed.map((_, page) => session.page(page));
        const methods = { page: () => session.page(0), glyphs: () => session.page(0, true) };
        assert.ok(!session.capabilities().pageDesigns);
        if (timed.has(key)) {
          times[key] ??= {};
          times[key][host] = Object.fromEntries(Object.entries(methods).map(([name, run]) => [name, measure(run, run())]));
        }
        results.push({ key, summary, lean, detailed });
      } catch (error) {
        console.error(key, host);
        throw error;
      } finally {
        session.close();
      }
    }
    if (!results.length) continue;
    assert.deepEqual(results[0], results[1], key);
    const before = results[0];
    if (trace) projection.push(JSON.stringify(before));
    pages.push(digest(before));
    sheets += before.detailed.length;
  }
  controls[group] = { inputs: digest(original), responses: digest(pages), cases: corpus.length, sheets, rejected };
  if (baseline) assert.deepEqual(controls[group], baseline.controls[group], group + ' default page changed');
  console.log(group, controls[group]);
}
const report = { controls, times };
if (trace) writeFileSync(trace, projection.join('\n') + '\n', { flag: 'wx' });
writeFileSync(output, JSON.stringify(report, null, 2) + '\n', { flag: 'wx' });
