// Compare two split builds with the same book, API and bundled fonts.
// Run after building the postext package. Keep only the hashes between runs.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { SessionLibrary } from '../../../packages/postext/dist/session/index.js';

const [book, before, after] = process.argv.slice(2);
if (!after) throw new Error('usage: compare-writers.mjs BOOK.postext FIRST.wasm SECOND.wasm');
const bytes = readFileSync(book);
const digest = data => createHash('sha256').update(data).digest('hex');

async function publish(file) {
  const library = await SessionLibrary.fromWasm(readFileSync(file));
  const session = library.session();
  try {
    assert.equal(session.capabilities().writersPending, true);
    session.bundledFonts();
    session.open(bytes);
    const summary = session.compose();
    const revision = session.revision;
    const tree = digest(session.documentTree());
    const diagnostics = session.diagnostics();
    await session.loadWriters(readFileSync(file + '.writers.wasm'));
    assert.equal(session.revision, revision);
    assert.equal(digest(session.documentTree()), tree);
    const reports = {};
    for (const format of session.capabilities().formats) {
      const out = session.export(format);
      assert(out.length, `no output for ${format}`);
      reports[format] = { size: out.length, sha256: digest(out), diagnostics: session.exportDiagnostics() };
    }
    assert(Object.keys(reports).length > 0);
    return { summary, tree, diagnostics, reports };
  } finally {
    session.close();
  }
}

const baseline = await publish(before);
const candidate = await publish(after);
assert.deepEqual(candidate.summary, baseline.summary);
assert.deepEqual(candidate.diagnostics, baseline.diagnostics);
assert.equal(candidate.tree, baseline.tree);
assert.deepEqual(Object.keys(candidate.reports), Object.keys(baseline.reports));
for (const [format, result] of Object.entries(candidate.reports)) {
  assert.deepEqual(result, baseline.reports[format], format);
  console.log(`${format}  ${result.size} bytes  ${result.sha256}`);
}
console.log(`${candidate.summary.pages} pages, ${Object.keys(candidate.reports).length} matching outputs`);
