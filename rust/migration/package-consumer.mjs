// Copy beside node_modules in an otherwise empty directory, outside the
// workspace. Run against the actual npm tarball, never a workspace symlink.
import assert from 'node:assert/strict';
import { isMainThread, parentPort, Worker } from 'node:worker_threads';
import { fileURLToPath } from 'node:url';
import { readFileSync, realpathSync } from 'node:fs';
import { join } from 'node:path';

const root = realpathSync(fileURLToPath(new URL('./node_modules/postext', import.meta.url)));
assert.equal(root, join(realpathSync(fileURLToPath(new URL('.', import.meta.url))), 'node_modules', 'postext'));
assert.ok(realpathSync(fileURLToPath(import.meta.resolve('postext'))).startsWith(root));
globalThis.fetch = async () => { throw new Error('an installed offline engine cannot fetch dependencies'); };

if (!isMainThread) {
  // A real worker thread with the browser's message API, without a canvas,
  // a DOM, a font registry, or an explicitly supplied WASM module.
  globalThis.self = {
    addEventListener(type, listener) {
      assert.equal(type, 'message');
      parentPort.on('message', data => listener({ data }));
    },
    postMessage: (data, transfers) => parentPort.postMessage(data, transfers),
    close: () => parentPort.close(),
  };
  await import('postext/worker/entry');
} else {
  const { buildDocument, buildDocumentAsync, createLayoutTapes, createLayoutAhead, BuildCancelledError } = await import('postext');
  const content = { markdown: '# In process\n\nA sentence with *emphasis* and 日本語.\n\nA second paragraph.' };
  const doc = buildDocument(content);
  assert.equal(doc.pages.length, 1);
  assert.equal(doc.blocks[0].lines[0].text, 'In process');
  const lines = doc => doc.blocks.flatMap(b => b.lines.map(l => [l.text, l.bbox, l.baseline]));
  const writing = { markdown: 'Hi 👋  ', editing: true };
  const page = buildDocument(writing);
  assert.equal(page.editing, true);
  assert.equal(page.blocks[0].lines[0].hangingSpaces.count, 2);
  assert.deepEqual(Array.from(page.blocks[0].sourceMap), [0, 1, 2, 3, 4, 5, 6]);
  assert.ok(!buildDocument({ markdown: writing.markdown }).blocks[0].lines[0].hangingSpaces);
  // The forecast must never apply a source shift to a document still
  // being painted. Check both shifted and newly rendered pages.
  const prose = 'Café and honey from the hives. '.repeat(5);
  for (const n of [3, 60]) {
    const markdown = Array.from({ length: n }, () => prose.trim()).join('\n\n');
    const config = { layout: { layoutType: 'single' } };
    const source = { markdown, editing: true };
    const before = buildDocument(source, config);
    const original = JSON.stringify(before);
    const ahead = createLayoutAhead({ content: { editing: true }, config, budget: 1e6 });
    const start = markdown.indexOf('honey');
    const edit = text => ahead.edit(before, markdown, { start, end: start, text });
    assert.equal(edit('').document, before);
    for (const key of ['s', '\n\n', '\\\n']) {
      const prediction = edit(key);
      assert.equal(prediction.refused, undefined);
      if (n === 3 && key.includes('\n')) assert.ok(!prediction.whole);
      const next = markdown.slice(0, start) + key + markdown.slice(start);
      assert.equal(prediction.markdown, next);
      assert.deepEqual(prediction.document, buildDocument({ ...source, markdown: next }, config));
      assert.equal(JSON.stringify(before), original);
    }
    assert.equal(edit('\r').refused, 'edit');
  }
  const passes = [];
  const asyncDoc = await buildDocumentAsync(content, undefined, undefined, { onPass: p => passes.push(p) });
  assert.deepEqual(lines(asyncDoc), lines(doc));
  assert.equal(passes.at(-1).pages, 1);
  assert.throws(() => buildDocument(content, undefined, undefined, { shouldCancel: () => true }), BuildCancelledError);
  const tapes = createLayoutTapes();
  const after = { markdown: content.markdown.replace('sentence', 'line') };
  buildDocument(content, undefined, undefined, { tapes });
  const edited = buildDocument(after, undefined, undefined, { tapes });
  assert.deepEqual(lines(edited), lines(buildDocument(after)));
  assert.notDeepEqual(lines(edited), lines(doc));

  const { createLayoutWorker, packagedLayoutModule, packagedLayoutId } = await import('postext/worker');
  assert.match(packagedLayoutId, /^[0-9a-f]{16}$/);
  const sessionWasm = await packagedLayoutModule();
  assert.ok(sessionWasm instanceof WebAssembly.Module);
  assert.equal(sessionWasm, await packagedLayoutModule());
  const thread = new Worker(new URL(import.meta.url));
  const timeout = setTimeout(() => { throw new Error('the installed worker did not answer'); }, 30000);
  const worker = {
    addEventListener(event, listener) {
      thread.on(event, event === 'message' ? data => listener({ data }) : listener);
    },
    postMessage: (...args) => thread.postMessage(...args),
    terminate: () => thread.terminate(),
  };
  const api = createLayoutWorker({ worker });
  const stats = [];
  const options = { onStats: report => stats.push(report) };
  try {
    assert.deepEqual(lines(await api.build(content, undefined, { tapesKey: 'chapter', ...options })), lines(doc));
    assert.deepEqual(lines(await api.build(after, undefined, { tapesKey: 'chapter', ...options })), lines(edited));
    assert.ok(stats[1].reflow);
    const typed = await api.build(writing, undefined, { tapesKey: 'chapter', ...options });
    assert.equal(typed.editing, true);
    assert.deepEqual(typed.blocks[0].lines[0].hangingSpaces, page.blocks[0].lines[0].hangingSpaces);
    const more = await api.build({ ...writing, markdown: writing.markdown + ' ' }, undefined, { tapesKey: 'chapter', ...options });
    assert.equal(more.blocks[0].lines[0].hangingSpaces.count, 3);
    assert.ok(stats.at(-1).reflow);
    const ref = await api.useEngine('typescript');
    assert.equal(ref.engine, 'native');
    assert.match(ref.reason, /checkout/);
    await api.warm(after, undefined, { cacheKey: 'chapter', ...options });
    assert.deepEqual(lines(await api.build(after, undefined, { cacheKey: 'chapter', ...options })), lines(edited));
    assert.equal(stats.at(-1).cached, true);
    assert.ok(stats.length >= 4 && stats.every(r => r.engine === 'native' && !r.engineReason));
    await assert.rejects(api.useEngine('native', { sessionWasm, packagedId: 'stale' }), /stale/);
    assert.deepEqual(await api.useEngine('native', { sessionWasm, packagedId: packagedLayoutId }), { engine: 'native' });
    if (process.argv[2]) {
      // Register Open Sans under both an unknown and an embedded family.
      for (const family of ['Offline test face', 'EB Garamond']) {
        const isBundled = family === 'EB Garamond';
        const settings = { bodyText: { fontFamily: family } };
        const paragraph = { markdown: 'The quick brown fox jumps over the lazy dog.' };
        const fallback = await api.build(paragraph, settings, { cacheKey: 'face', ...options });
        assert.equal(!!stats.at(-1).missingFonts?.includes(family), !isBundled);
        const buffer = Uint8Array.from(readFileSync(process.argv[2])).buffer;
        await api.registerFonts([{ family, weight: '400', style: 'normal', buffer }]);
        const loaded = await api.build(paragraph, settings, { cacheKey: 'face', ...options });
        assert.ok(!stats.at(-1).missingFonts?.includes(family));
        assert.notDeepEqual(lines(loaded), lines(fallback));
        await api.unregisterFonts([family]);
        assert.deepEqual(lines(await api.build(paragraph, settings, { cacheKey: 'face', ...options })), lines(fallback));
      }
    }
    // Bad modules must fail explicitly. The worker must settle the request
    // and still serve the next build from the previous engine.
    await assert.rejects(api.useEngine('native', { sessionWasm: new Uint8Array([0]).buffer }));
    assert.deepEqual(lines(await api.build(content, undefined, options)), lines(doc));
    assert.equal(stats.at(-1).engine, 'native');
  } finally {
    clearTimeout(timeout);
    api.dispose();
  }
  console.log('installed package: sync, async, cancellation, edit, worker, cache, failure recovery and no reference switch passed');
}
