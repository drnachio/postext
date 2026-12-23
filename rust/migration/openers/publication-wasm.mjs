// Invoke the Rust example without a WASI, filesystem or JavaScript import.
// Only the export itself is timed. Re-reading memory outside the timer
// also covers growth of the linear memory during a call.
import assert from 'node:assert/strict';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const [, , modulePath, out, ...args] = process.argv;
const smoke = args.includes('--smoke');
const boxes = args.includes('--callouts');
const sections = args.includes('--sections');
const tall = args.includes('--tall-pages');
const pages = tall || args.includes('--tab-pages');
const proofs = args.includes('--proofs');
const tabs = proofs || pages || args.includes('--tabs');
const bidi = args.includes('--bidi');
const fit = bidi || args.includes('--word-fit');
const words = fit || tabs || sections || boxes || args.includes('--figure-words');
assert(modulePath && out && args.every(x => ['--smoke', '--figure-words', '--callouts', '--sections', '--tabs', '--tab-pages', '--proofs', '--word-fit', '--true-bold', '--bidi', '--source-locale', '--tall-pages'].includes(x)));
const bytes = readFileSync(modulePath);
const module = new WebAssembly.Module(bytes);
assert.deepEqual(WebAssembly.Module.imports(module), []);
const { memory, title_load, title_export, title_bytes, title_diagnostics, title_diagnostic_bytes } = new WebAssembly.Instance(module).exports;
const names = [
  'ua1.pdf', 'ua2.pdf', 'basic.pdf', 'flow.epub', 'fixed.epub', 'fixed.html',
  'flow.html', 'page.svg', 'page.png', 'book.idml', 'book.docx', 'facsimile.docx', 'manuscript.docx', 'embedded.docx',
];
const results = [];
mkdirSync(out);
const inputs = words ? Object.keys(JSON.parse(readFileSync(new URL(tall ? './note-publications.json' : bidi ? './word-bidi.json' : fit ? './word-fit.json' : proofs ? './word-proofs.json' : tabs ? './word-tabs.json' : sections ? './word-sections.json' : boxes ? './word-boxes.json' : './figure-words.json',import.meta.url)))).sort() : ['page','column'];
for (const [variant, span] of inputs.entries()) {
  const dir = join(out, span);
  mkdirSync(dir);
  assert.equal(title_load(variant + (words ? 2 : 0), tall ? 9 : bidi ? (args.includes('--source-locale') ? 8 : 7) : fit ? (args.includes('--true-bold') ? 6 : 5) : proofs ? 4 : tabs ? 3 : sections ? 2 : Number(boxes)), names.length);
  for (const [index, file] of names.entries()) {
    if (fit ? !['facsimile.docx','embedded.docx'].includes(file) :
        pages ? !['ua1.pdf','fixed.epub','flow.epub','fixed.html','book.idml'].includes(file) :
        words && !['book.docx','manuscript.docx','facsimile.docx'].includes(file)) continue;
    const samples = [];
    let first, log;
    for (let n = smoke ? 0 : -5; n < (smoke ? 1 : 101); n++) {
      const start = performance.now();
      const size = title_export(index);
      const elapsed = performance.now() - start;
      assert(size > 0);
      if (n >= 0) samples.push(elapsed);
      const artifact = new Uint8Array(memory.buffer, title_bytes(), size);
      if (!first) {
        first = Buffer.from(artifact);
        writeFileSync(join(dir, file), first, { flag: 'wx' });
      }
      assert(first.equals(artifact), 'non-deterministic ' + span + ' ' + file);
      // Older archived fixtures expose only the artifact. A diagnostic
      // request can grow memory, so take a fresh view after the call.
      if (title_diagnostics) {
        const length = title_diagnostics();
        assert(length > 0);
        const messages = new Uint8Array(memory.buffer, title_diagnostic_bytes(), length);
        if (!log) {
          log = Buffer.from(messages);
          writeFileSync(join(dir, file + '.log'), log, { flag: 'wx' });
        }
        assert(log.equals(messages), 'non-deterministic diagnostics ' + span + ' ' + file);
      }
    }
    samples.sort((a, b) => a - b);
    results.push({ span, file, bytes: first.length, ...(smoke ? {} : {
      p50: samples[50], p95: samples[95], p99: samples[99],
    }) });
  }
}
writeFileSync(join(out, 'report.json'), JSON.stringify({
  engine: 'bare', node: process.version, unit: 'ms',
  samples: smoke ? 0 : 101, warmups: smoke ? 0 : 5, results,
  artifactBytes: bytes.length, linearMemoryAtEnd: memory.buffer.byteLength,
}, null, 2) + '\n', { flag: 'wx' });
