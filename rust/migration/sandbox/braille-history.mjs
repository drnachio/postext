// Isolate each correction made to the comparison writer after 1.149.1.
// Hold parsing, citation styles, resources and chapters fixed. Verify the
// two ends against the npm distribution and the checkout on every book.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { isDeepStrictEqual } from 'node:util';
import { root, work } from './modules.mjs';

const revisions = [
  '658012a7a423353615d81f85bc2402f41813c4cf', // v1.149.1
  'd8b3db6a2280dfaac903c1f2e65b652df5e3f26c', // citations
  '9870346a50e919871584a8810b809f3db5a78e1d', // chips and notes
  '76c286503cd9876d87df8e302f06cb87e1bf8faf', // referenced figures and tables
  'f179bc6273c232512a3e997c32aa7209a5d68074', // endnotes and part titles
];

async function writer(revision) {
  const ts = createRequire(join(root, 'packages/postext/package.json'))('typescript');
  const git = (...args) => execFileSync('git', args, { cwd: root, encoding: 'utf8' });
  const tree = revision + ':packages/postext/src/braille';
  const files = git('ls-tree', '--name-only', tree).trim().split('\n');
  const dir = mkdtempSync(join(work, 'js/node_modules/postext/dist/braille-'));
  try {
    for (const name of files) {
      assert.match(name, /^\w+\.ts$/);
      const { outputText } = ts.transpileModule(git('show', tree + '/' + name), {
        fileName: name, compilerOptions: { module: ts.ModuleKind.ESNext, target: ts.ScriptTarget.ES2022 },
      });
      writeFileSync(join(dir, name.replace(/\.ts$/, '.js')), outputText);
    }
    return await import(pathToFileURL(join(dir, 'index.js')));
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

function fields(book) {
  const { brf, pef, count, title, lang, settings, warnings } = book;
  return { brf, pef, count, title, lang, settings, warnings };
}

export async function history(reference, checkout) {
  const published = readFileSync(join(reference, 'dist/braille/index.js'));
  assert.equal(createHash('sha256').update(published).digest('hex'),
    'e8c4a57a7c8b6c46018c83a5318ca21aab82fb43197425e8ca3e58da33205071',
    'use the public postext@1.149.1 package for --reference, not a local build');
  const writers = await Promise.all(revisions.map(writer));
  const digest = createHash('sha256');
  const changes = {};
  async function render(api, options, meta) {
    const book = await api.renderToBrf(options);
    return fields({ ...book, pef: api.brailleToPef(book, meta), count: book.pages.length });
  }
  return {
    async check(name, options, meta, original, current) {
      const initial = fields(original), final = fields(current);
      const outputs = [];
      for (const api of writers) outputs.push(await render(api, options, meta));
      assert.deepEqual(outputs[0], initial, name + ' differs from the published writer');
      assert.deepEqual(outputs.at(-1), await render(checkout, options, meta), name + ' differs from the checkout');
      outputs.push(final);
      digest.update(JSON.stringify([name, outputs]) + '\n');
      const steps = {};
      for (let i = 1; i < outputs.length; ++i) {
        const a = outputs[i - 1], b = outputs[i];
        const diff = Object.keys(b).filter(key => !isDeepStrictEqual(a[key], b[key]));
        if (diff.length) steps[revisions[i]?.slice(0, 10) ?? 'rust'] = diff.join(' ');
      }
      if (Object.keys(steps).length) changes[name] = { pages: outputs.map(b => b.count), steps };
    },
    finish(books) {
      return { books, sha256: digest.digest('hex'), changes };
    },
  };
}
