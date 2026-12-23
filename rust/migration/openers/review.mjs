// Word review uses the existing 1.x JS reader, or only the Rust module.
// The harness leaves input loading and verification outside the timer.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

const [, , dir, engine, ...args] = process.argv;
const smoke = args.includes('--smoke');
const require = createRequire(new URL('../../../packages/postext-cli/package.json', import.meta.url));

async function replay() {
  if (engine === 'wasm' || engine === 'native') {
    const load = name => import(pathToFileURL(require.resolve(name)).href);
    const p = await load('postext'), word = await load('postext/word');
    assert.equal(p.activeEngineKind(), engine);
    return (bytes, chapters) => {
      let revision;
      const resources = chapters[0]?.resources;
      return {
        run() { revision = word.applyDocxEdits(bytes, { chapters, resources }); },
        result() {
          const { edits, changed } = revision;
          const art = (revision.resources ?? resources)?.find(r => r.id === 'lamp');
          const fields = art ? { fields: [art.caption,art.note,art.altText] } : {};
          return { markdown: revision.chapters[0].markdown, changed, edits, diagnostics: [], ...fields };
        },
      };
    };
  }
  assert.equal(engine, 'bare');
  const module = new WebAssembly.Module(readFileSync(args[0]));
  assert.deepEqual(WebAssembly.Module.imports(module), []);
  const { memory, review_buffer, review_source, review_load, review_run, review_result } = new WebAssembly.Instance(module).exports;
  const load = bytes => {
    const put = review_buffer(bytes.length);
    assert(put);
    new Uint8Array(memory.buffer, put, bytes.length).set(bytes);
  };
  return (bytes, chapters) => {
    load(Buffer.from(JSON.stringify(chapters)));
    review_source();
    load(bytes);
    review_load();
    return {
      run: review_run,
      result() {
        const size = review_result();
        const pos = review_buffer(size);
        assert(pos && size);
        return JSON.parse(Buffer.from(memory.buffer, pos, size).toString('utf8'));
      },
    };
  };
}

const setup = await replay();
for (const request of readFileSync(join(dir, 'requests'), 'utf8').trim().split('\n')) {
  const { id, chapters } = JSON.parse(request);
  assert.match(id, /^[\w-]+$/);
  const bytes = new Uint8Array(readFileSync(join(dir, id + '.docx')));
  const runner = setup(bytes, chapters);
  runner.run();
  const result = runner.result();
  const samples = [];
  if (!smoke) {
    for (let n = -4; n < 101; n++) {
      const start = performance.now();
      runner.run();
      const elapsed = performance.now() - start;
      if (n >= 0) samples.push(elapsed);
      assert.deepEqual(runner.result(), result);
    }
    samples.sort((a, b) => a - b);
  }
  console.log(JSON.stringify({ id, result, ...(smoke ? {} : { ms: [samples[50], samples[95], samples[99]] }) }));
}
