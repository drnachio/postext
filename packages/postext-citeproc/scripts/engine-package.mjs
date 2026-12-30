// Match the peer built by the workspace. A checkout can run the
// historical formatter, but only the Rust adapter can be packed.
import { existsSync, readFileSync, readdirSync, renameSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const path = fileURLToPath(new URL('../dist/', import.meta.url));
const peer = new URL('../../postext/.postext-build/distribution.json', import.meta.url);
const native = existsSync(peer);
const verify = process.argv.includes('--verify');
const pkg = JSON.parse(readFileSync(new URL('../package.json', import.meta.url), 'utf8'));
if (!native && (verify || Number(pkg.version.split('.')[0]) >= 2)) {
  throw new Error('Build the Rust postext peer before packing the citation adapter');
}
if (!verify) {
  for (const ext of ['js', 'd.ts']) {
    const source = join(path, `engine.native.${ext}`);
    if (native) renameSync(source, join(path, `engine.${ext}`));
    else rmSync(source);
  }
}
if (native) {
  if (pkg.dependencies?.citeproc || pkg.optionalDependencies?.citeproc || pkg.peerDependencies?.citeproc) {
    throw new Error('citeproc-js is a checkout-only development dependency');
  }
  if (!existsSync(join(path, 'engine.js'))) throw new Error('Missing citation adapter');
  for (const name of readdirSync(path, { recursive: true })) {
    if (!name.endsWith('.js')) continue;
    const source = readFileSync(join(path, name), 'utf8');
    if (/["']citeproc["']/.test(source) || (name === 'engine.js' && !source.includes('createCslProcessor'))) {
      throw new Error(`Unexpected citation implementation in ${name}`);
    }
  }
}
