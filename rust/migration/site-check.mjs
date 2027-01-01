// Check the production site consumers actually download. The package check
// proves the provenance of the inputs. Next emits a second set of files.
import { strict as assert } from 'node:assert';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync, readdirSync } from 'node:fs';
import { basename, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../..', import.meta.url));
const site = resolve(process.argv[2] ?? join(root, 'apps/web'));
const pkg = join(root, 'packages/postext');
execFileSync(process.execPath, [join(pkg, 'scripts/engine-package.mjs'), '--verify'], { stdio: 'inherit' });

const sha256 = bytes => createHash('sha256').update(bytes).digest('hex');
const assets = [
  'knuthPlass/wasm/postext.wasm',
  'knuthPlass/wasm/postext-writers.wasm',
  'shaping/harfbuzz-subset.wasm',
].map(path => {
  const bytes = readFileSync(join(pkg, 'dist', path));
  return { path, sha: sha256(bytes), size: bytes.length };
});

// Even an inlined 1.x dependency has no .wasm file to count. Read the
// signatures from the checkout so regenerating the tables keeps this check.
const embedded = [
  'knuthPlass/wasm/bytes.generated.ts',
  'hyphenation/patterns/core/enUs.ts',
  'measure/wordLists/data/thai.ts',
  'math/cyrillicGlyphs.ts',
].map(path => {
  const [signature] = readFileSync(join(pkg, 'src', path), 'utf8').match(/[A-Za-z0-9+/]{96}/) ?? [];
  assert(signature, `no embedded data in ${path}`);
  return { path, signature };
});

const urls = new Set();
const buildId = assets[0].sha.slice(0, 16);
let foundId = false;
for (const dir of ['.next/static', '.next/server', 'public']) {
  const folder = join(site, dir);
  const browser = dir === '.next/static';
  for (const file of readdirSync(folder, { recursive: true })) {
    const path = join(folder, file);
    if (/\.wasm(?:\.(?:deflate|br|gz))?$/.test(file)) {
      assert(browser, `redundant WASM outside static assets: ${path}`);
      const hash = sha256(readFileSync(path));
      const asset = assets.find(item => item.sha === hash);
      assert(asset, `unexpected WASM in ${path}`);
      assert(!asset.file, `duplicate of ${asset.file} in ${path}`);
      asset.file = basename(file);
    }
    if (!/\.[cm]?js$/.test(file)) continue;
    const source = readFileSync(path, 'utf8');
    for (const item of embedded) {
      assert(!source.includes(item.signature), `inlined ${item.path} in ${path}`);
    }
    if (browser) {
      foundId ||= source.includes(buildId);
      for (const [url] of source.matchAll(/[\w.-]+\.wasm\b/g)) urls.add(url);
    }
  }
}
assert(foundId, `site does not use native build ${buildId}`);
for (const asset of assets) {
  assert(asset.file, `missing ${asset.path}`);
  assert(urls.has(asset.file), `no browser reference to ${asset.file}`);
  console.log(`${asset.file}  ${asset.size} bytes  ${asset.sha}`);
}
