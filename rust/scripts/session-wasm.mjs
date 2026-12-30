// Builds the session module, postext_session.wasm, with the pinned
// toolchain and without the names of the folders of this machine in it:
//
//   node rust/scripts/session-wasm.mjs OUT.wasm [--layout | --web | --features idml-import] [--repeat]
//
// It prints the SHA-256 and the size. --repeat takes two copies of the
// sources, in folders with names of different lengths, builds each from
// nothing and fails when the two modules differ. The copies and their
// targets are in the target folder and are removed at the end. The --web
// build needs Binaryen 133 and writes OUT.wasm and OUT.wasm.writers.wasm.
// Other builds are the single module produced by Cargo.
// CARGO_BUILD_JOBS and CARGO_NET_OFFLINE work as for cargo.

import { execFileSync } from 'node:child_process';
import { splitWriters } from './split-writers.mjs';
import { createHash } from 'node:crypto';
import { cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { brotliCompressSync, gzipSync } from 'node:zlib';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const args = process.argv.slice(2);
const repeat = args.includes('--repeat');
const at = args.indexOf('--features');
const layout = args.includes('--layout');
const web = args.includes('--web');
if ([layout, web, at >= 0].filter(Boolean).length > 1) throw new Error('--layout, --web and --features are separate builds');
const features = web ? ['web', 'bundled-fonts', 'deferred-writers'] : layout ? ['layout-ffi'] : at < 0 ? [] : args[at + 1].split(',').filter(Boolean);
const out = args.find((a, i) => !a.startsWith('--') && (at < 0 || i !== at + 1));
if (!out) throw new Error('usage: session-wasm.mjs OUT.wasm [--layout | --web | --features a,b] [--repeat]');

const pinned = /channel = "(.+)"/.exec(readFileSync(join(root, 'rust/rust-toolchain.toml'), 'utf8'))[1];
const say = (cmd, flags) => execFileSync(cmd, flags, { cwd: join(root, 'rust'), encoding: 'utf8' }).trim();
const version = say('rustc', ['-V']);
if (!version.startsWith(`rustc ${pinned} `)) throw new Error(`rust-toolchain.toml pins ${pinned}, and this is ${version}`);
const sysroot = say('rustc', ['--print', 'sysroot']);
const cargoHome = resolve(process.env.CARGO_HOME || join(homedir(), '.cargo'));

/** Build from the checkout `from` in the folder `target`. */
function build(from, target) {
  const flags = [
    `--remap-path-prefix=${cargoHome}=/cargo`,
    `--remap-path-prefix=${sysroot}=/rust`,
    `--remap-path-prefix=${from}=/postext`,
  ];
  // Limit LLVM inlining in the web build. Large function bodies also cost
  // memory in the host's optimizing compiler (see BENCHMARKS.md).
  if (web) flags.push('-C', 'llvm-args=-inline-threshold=65');
  const env = { ...process.env, CARGO_TARGET_DIR: target, CARGO_INCREMENTAL: '0', CARGO_ENCODED_RUSTFLAGS: flags.join('\x1f') };
  delete env.RUSTFLAGS;
  // A directly invoked macOS toolchain may need this to load libLLVM in rust-lld.
  if (process.platform === 'darwin') {
    env.DYLD_FALLBACK_LIBRARY_PATH = [join(sysroot, 'lib'), env.DYLD_FALLBACK_LIBRARY_PATH].filter(Boolean).join(':');
  }
  // Settings of the machine that change what the compiler writes.
  for (const key of Object.keys(env)) if (key.startsWith('CARGO_PROFILE_')) delete env[key];
  // Keep function names for the splitter. Neither output retains them.
  env.CARGO_PROFILE_RELEASE_STRIP = web ? 'debuginfo' : 'symbols';
  // Measured on the same recorded Sandbox builds (BENCHMARKS.md).
  if (web) env.CARGO_PROFILE_RELEASE_OPT_LEVEL = '2';
  execFileSync('cargo', ['build', '--locked', '--release', '--target', 'wasm32-unknown-unknown', '-p', 'postext-session',
    ...(layout || web ? ['--no-default-features'] : []), ...(features.length ? ['--features', features.join(',')] : [])], { cwd: join(from, 'rust'), stdio: 'inherit', env });
  const bytes = readFileSync(join(target, 'wasm32-unknown-unknown/release/postext_session.wasm'));
  // Cargo can produce a valid empty cdylib if the ABI feature is disabled.
  // Check the contract before replacing a working module.
  const { exports: api } = new WebAssembly.Instance(new WebAssembly.Module(bytes), {});
  for (const name of ['px_version', 'px_new', 'px_close', 'px_prepare', 'px_call', 'px_len', 'px_data']) {
    if (typeof api[name] !== 'function') throw new Error(`session module lacks ${name}`);
  }
  if (!(api.memory instanceof WebAssembly.Memory) || api.px_version() !== 1) throw new Error('incompatible session ABI');
  const id = api.px_new();
  if (!id || api.px_close(id) !== 1) throw new Error('could not open and close a session');
  if (features.includes('web')) {
    const ctx = api.lb_new();
    if (!ctx || !api.lb_items(ctx, 1) || typeof api.lb_break !== 'function') throw new Error('missing line breaker');
    api.lb_free(ctx);
  }
  return web ? splitWriters(bytes) : { primary: bytes };
}

const targets = resolve(root, 'rust', process.env.CARGO_TARGET_DIR || 'target');
const sha = (bytes) => createHash('sha256').update(bytes).digest('hex');
let result;
if (repeat) {
  const work = join(targets, 'session-wasm');
  rmSync(work, { recursive: true, force: true });
  try {
    // Both are copied before the first build: the checkout may change.
    const copies = ['a', 'another-folder'].map((name) => join(work, name));
    const parts = ['Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml', 'crates', 'bench', 'tools'].map((p) => `rust/${p}`);
    for (const part of [...parts, 'packages/postext/icc', 'packages/postext-cli/fonts']) {
      mkdirSync(dirname(join(copies[0], part)), { recursive: true });
      cpSync(join(root, part), join(copies[0], part), { recursive: true, filter: (p) => !/[\\/](target|node_modules)$/.test(p) });
    }
    cpSync(copies[0], copies[1], { recursive: true });
    const built = copies.map((copy) => {
      const wasm = build(copy, join(copy, 'target'));
      rmSync(join(copy, 'target'), { recursive: true, force: true });
      console.log(`${sha(wasm.primary)}  ${wasm.primary.length} bytes`);
      return wasm;
    });
    result = built[0];
    for (const part of web ? ['primary', 'secondary'] : ['primary']) {
      if (!result[part].equals(built[1][part])) {
        const name = part === 'primary' ? out : `${out}.writers.wasm`;
        writeFileSync(`${name}.first`, result[part]);
        writeFileSync(name, built[1][part]);
        throw new Error(`the two builds differ: compare ${name}.first and ${name}`);
      }
    }
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
} else {
  result = build(root, targets);
}
function report(bytes) {
  for (const [what, path] of [['the checkout', root], ['the cargo home', cargoHome], ['the toolchain', sysroot]]) {
    if (bytes.includes(path)) throw new Error(`the module has the path of ${what}`);
  }
  return {
    sha256: sha(bytes), raw: bytes.length, gzip: gzipSync(bytes, { level: 9 }).length,
    brotli: brotliCompressSync(bytes).length,
  };
}
const measurements = {
  toolchain: version, features: layout || web ? features : ['ffi', 'pdf', ...features], builds: repeat ? 2 : 1,
  ...report(result.primary),
};
if (web) {
  measurements.writers = { ...report(result.secondary), link: result.id, functions: result.functions };
  writeFileSync(`${out}.writers.wasm`, result.secondary);
}
writeFileSync(out, result.primary);
console.log(JSON.stringify(measurements));
