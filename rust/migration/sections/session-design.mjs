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

function showElements(items, lines, page) {
  return items.map(element => {
    const { id, kind, bounds } = element;
    assert.ok(bounds.every(Number.isFinite));
    const text = [];
    if (kind === 'text') {
      const [a, b] = element.lines;
      assert.ok(0 <= a && a <= b && b <= lines.length);
      for (const line of lines.slice(a, b)) {
        let value = line.text;
        assert.equal(line.glyphs.length, line.glyphCount);
        if (element.leader) {
          const { at, text: leader } = element.leader;
          const bytes = Buffer.from(value);
          assert.equal(bytes[at], 32);
          value = bytes.subarray(0, at).toString() + leader + bytes.subarray(at + 1).toString();
        }
        text.push(value);
      }
    } else {
      assert.ok(['rule', 'box'].includes(kind));
      assert.equal(element.color.length, 4);
    }
    return [page, kind, id, text];
  });
}

function checkDesign(session, key, detailed, lean, methods, row) {
  const caps = session.capabilities();
  assert.ok(caps.pageDesigns && caps.contentInConfig);
  const claims = session.contentInConfig();
  const partLabels = [], partRows = [];
  if (key.startsWith('sections/')) assert.deepEqual(claims, row.warnings);
  const design = detailed.map((snapshot, page) => {
    const full = session.pageDesign(page, true);
    assert.deepEqual(session.page(page, true, true), { ...snapshot, design: full });
    const compact = session.pageDesign(page);
    assert.deepEqual(session.page(page, false, true), { ...lean[page], design: compact });
    assert.equal(full.revision, snapshot.revision);
    assert.equal(full.page, page);
    const { hidden, section, part, partBand, contents, running } = full;
    for (const h of hidden) {
      const f = snapshot.fragments[h.fragment];
      assert.deepEqual(f.block, h.block);
      assert.equal(f.role, 'heading');
      assert.equal(f.lines.length, 0);
      assert.deepEqual(f.source, h.source);
    }
    if (partBand) {
      const f = snapshot.fragments[partBand.fragment];
      assert.equal(part.opening, page);
      assert.deepEqual(f.block, part.block);
      assert.ok(part.titleSource);
      partLabels.push(...showElements(partBand.elements, f.lines, page));
    }
    for (const [i, entry] of contents.entries()) {
      const f = snapshot.fragments[entry.fragment];
      assert.equal(f.contents.level, 0);
      assert.equal(f.lines.length, 1);
      assert.ok(compact.contents[i].lines.every(l => l.glyphs === undefined));
      partRows.push(...showElements(entry.elements, entry.lines, page));
    }
    let previous = 0;
    for (const e of running) {
      const [a, b] = e.decorations;
      assert.ok(a >= previous && a < b && b <= snapshot.decorations.length);
      previous = b;
      const paint = snapshot.decorations.slice(a, b);
      assert.ok(paint.every(d => d.kind === (e.kind === 'box' || e.kind === 'rule' ? 'fill' : e.kind)));
      assert.ok(e.path.endsWith('/' + e.slot + '/elements/' + e.ordinal) || e.owner.kind === 'template');
      if (e.owner.kind === 'heading') assert.equal(e.owner.index, section.index);
      if (e.kind === 'box') assert.ok(e.panel);
    }
    if (key.startsWith('sections/')) {
      const expected = row.pages[page];
      for (const slot of ['header', 'footer']) {
        assert.deepEqual(running.filter(e => e.slot === slot).map(e => [e.id, e.kind, e.clip]),
          expected[slot].map(e => [e.id ?? null, e.kind, !!e.clip]));
      }
      const copy = running.filter(e => e.content);
      if (key === 'sections/our-world') {
        assert.deepEqual(copy.map(e => e.id), expected.header.filter(e => e.lines.length).map(e => e.id));
        assert.deepEqual(copy.filter(e => e.content.kind === 'heading').map(e => e.content.text), [hidden[0].title]);
        assert.ok(copy.some(e => e.content.spans.some(span => span.bold)));
      } else assert.equal(copy.length, 0);
    }
    return full;
  });
  const expected = row.observed?.design.map(([page, kind, id, , , lines]) => [page, kind, id, lines.map(l => l[0])]);
  if (key.startsWith('contents/')) assert.deepEqual(partRows, expected, key);
  if (key.startsWith('parts/')) assert.deepEqual(partLabels, expected, key);
  if (key.startsWith('parts/')) {
    const actual = design.flatMap(({ page, part }) => part?.opening === page
      ? [[page, part.number, part.title, part.palette, part.titleSource.start.utf16, part.titleSource.end.utf16]] : []);
    assert.deepEqual(actual, row.observed.parts);
  } else if (key.startsWith('contents/')) {
    const entries = design.flatMap(({ page, contents }) => contents.map(({ fragment }) => {
      const row = lean[page].fragments[fragment].contents;
      return [page, row.title];
    }));
    assert.deepEqual(entries, row.observed.parts.map(r => [r[0], r[2]]));
  } else {
    assert.deepEqual(design.flatMap(({ page, hidden }) => hidden.map(h =>
      [page, h.title, h.source.start.utf16, h.source.end.utf16])),
    row.pages.flatMap(({ headings }, page) => headings.filter(h => h.hidden).map(h => [page, h.text, ...h.source])));
    for (const { page, running } of design) {
      const target = row.pages[page];
      const visible = [...target.header, ...target.footer];
      for (const [j, e] of running.entries()) {
        assert.equal(e.path, visible[j].path);
        assert.ok(e.bounds.every((v, k) => Math.abs(v - visible[j].bounds[k]) < 1e-6));
      }
    }
  }
  Object.assign(methods, {
    design: () => session.pageDesign(0), designGlyphs: () => session.pageDesign(0, true),
    combined: () => session.page(0, false, true), content: () => session.contentInConfig(),
  });
  return { design, claims };
}

const controls = {}, times = {}, projection = [], extra = [];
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
        let details;
        if (baseline) {
          details = checkDesign(session, key, detailed, lean, methods, row);
        } else {
          assert.ok(!session.capabilities().pageDesigns);
        }
        if (timed.has(key)) {
          times[key] ??= {};
          times[key][host] = Object.fromEntries(Object.entries(methods).map(([name, run]) => [name, measure(run, run())]));
        }
        results.push({ key, summary, lean, detailed, details });
      } catch (error) {
        console.error(key, host);
        throw error;
      } finally {
        session.close();
      }
    }
    if (!results.length) continue;
    assert.deepEqual(results[0], results[1], key);
    const { details, ...before } = results[0];
    if (trace) projection.push(JSON.stringify({ ...before, details }));
    pages.push(digest(before));
    sheets += before.detailed.length;
    if (baseline) extra.push(digest(details));
  }
  controls[group] = { inputs: digest(original), responses: digest(pages), cases: corpus.length, sheets, rejected };
  if (baseline) assert.deepEqual(controls[group], baseline.controls[group], group + ' default page changed');
  console.log(group, controls[group]);
}
const report = { controls, times };
if (baseline) report.designs = digest(extra);
if (trace) writeFileSync(trace, projection.join('\n') + '\n', { flag: 'wx' });
writeFileSync(output, JSON.stringify(report, null, 2) + '\n', { flag: 'wx' });
