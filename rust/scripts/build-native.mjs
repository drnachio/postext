// Builds the engine's native N-API addon (`rust/crates/native`) with Rayon
// multi-threaded chapter & batch parallelism and copies it to
// `rust/native/postext_native.<platform>-<arch>.node` (#2409).
//
//   node rust/scripts/build-native.mjs [--target <rust-triple>] [--debug]
//
// The output directory (`rust/native/`) is gitignored and never packaged into
// the portable `postext` npm/JSR tarball (`postext_wasm` remains the universal
// zero-config fallback everywhere).

import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, statSync } from 'node:fs';
import { publishNative } from './publish-native.mjs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');

const argv = process.argv.slice(2);
let targetTriple = null;
let debug = false;
for (let i = 0; i < argv.length; i++) {
  if (argv[i] === '--target') targetTriple = argv[++i] ?? null;
  else if (argv[i] === '--debug') debug = true;
}

function platformArchFor(triple) {
  if (!triple) return `${process.platform}-${process.arch}`;
  const os = triple.includes('apple-darwin') ? 'darwin' : triple.includes('windows') ? 'win32' : 'linux';
  const arch = triple.startsWith('aarch64') ? 'arm64' : triple.startsWith('x86_64') ? 'x64' : process.arch;
  return `${os}-${arch}`;
}

function cdylibFileName(triple) {
  const os = triple
    ? (triple.includes('apple-darwin') ? 'darwin' : triple.includes('windows') ? 'win32' : 'linux')
    : process.platform;
  if (os === 'darwin') return 'libpostext_native.dylib';
  if (os === 'win32') return 'postext_native.dll';
  return 'libpostext_native.so';
}

const args = ['build', '-p', 'postext-native'];
if (!debug) args.push('--release');
if (targetTriple) args.push('--target', targetTriple);

execFileSync('cargo', args, { cwd: root, stdio: 'inherit' });

const profileDir = debug ? 'debug' : 'release';
const builtPath = targetTriple
  ? join(root, 'target', targetTriple, profileDir, cdylibFileName(targetTriple))
  : join(root, 'target', profileDir, cdylibFileName(null));

if (!existsSync(builtPath)) {
  throw new Error(`postext-native build artifact not found at ${builtPath}`);
}

const outDir = join(root, 'native');
mkdirSync(outDir, { recursive: true });
const outFile = join(outDir, `postext_native.${platformArchFor(targetTriple)}.node`);
publishNative(builtPath, outFile);

const sizeKB = (statSync(outFile).size / 1024).toFixed(1);
console.log(`${outFile} (${sizeKB} KiB)`);
