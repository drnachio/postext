// Called by ink-drawing.py. Compile both PDFs through the installed package.
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const [pkg, folder] = process.argv.slice(2);
const { SessionLibrary } = await import(pathToFileURL(resolve(pkg, 'dist/session/index.js')));
const library = await SessionLibrary.fromPackage();
for (const name of ['screen', 'press']) {
  const session = library.session();
  try {
    session.bundledFonts();
    session.open(readFileSync(join(folder, name + '.postext')));
    assert.equal(session.compose().pages, 1);
    if (name === 'press') {
      const checks = session.printChecks('cmyk', 'press.icc');
      assert.deepEqual(checks.pageNumbers, [1]);
    }
    await session.loadWriters();
    const options = name === 'press' ? { pdf: { colorSpace: 'cmyk', profileFile: 'press.icc' } } : {};
    const pdf = session.export('pdf', options);
    assert.deepEqual(session.exportDiagnostics(), []);
    writeFileSync(join(folder, 'wasm-' + name + '.pdf'), pdf);
  } finally {
    session.close();
  }
}
