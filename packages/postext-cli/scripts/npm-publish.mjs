// Publish the CLI to npm (release workflow, after the executables are
// built into bin/): one package per platform holding its executable
// (postext-cli-linux-x64…, with `os`/`cpu`/`libc` so npm installs only the
// matching one), then `postext-cli` itself, a launcher that depends on all
// of them as optional dependencies (the esbuild pattern). Plain Node, no
// dependencies. `--dry-run` packs without publishing.
//
//   node scripts/npm-publish.mjs [--dry-run]

import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { chmodSync, copyFileSync, lstatSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { fileName, PLATFORMS } from './targets.mjs';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const OUT = join(ROOT, 'npm', 'dist');
const flags = process.argv.slice(2);
if (flags.some(flag => !['--dry-run', '--verify'].includes(flag))) throw new Error('expected --dry-run or --verify');
const dryRun = flags.includes('--dry-run');
const pkg = JSON.parse(readFileSync(join(ROOT, 'package.json'), 'utf8'));
const version = pkg.version;

const common = {
  version,
  license: pkg.license,
  author: pkg.author,
  contributors: pkg.contributors,
  homepage: pkg.homepage,
  repository: pkg.repository,
};

function publish(dir) {
  const args = ['publish', '--access', 'public', ...(dryRun ? ['--dry-run'] : [])];
  console.log(`npm ${args.join(' ')}  (${dir})`);
  execFileSync('npm', args, { cwd: dir, stdio: 'inherit' });
}

// Finish checking all platforms before the first irreversible publication.
// The release job has already validated each target's build metadata.
const bin = join(ROOT, 'bin');
const checksums = PLATFORMS.map(target => {
  const name = fileName(target);
  const source = join(bin, name);
  const stat = lstatSync(source);
  if (!stat.isFile() || !stat.size) throw new Error(`Invalid executable: ${name}`);
  const sha = createHash('sha256').update(readFileSync(source)).digest('hex');
  return `${sha}  ${name}`;
});
if (readFileSync(join(bin, 'SHA256SUMS'), 'utf8') !== checksums.sort().join('\n') + '\n') {
  throw new Error('The native CLI files do not match SHA256SUMS');
}
if (!readFileSync(join(bin, 'readme.txt'), 'utf8').startsWith(`postext command line ${version}\n`)) {
  throw new Error('The native CLI release has a different version');
}
if (flags.includes('--verify')) process.exit(0);

rmSync(OUT, { recursive: true, force: true });
const optional = {};
for (const p of PLATFORMS) {
  const file = fileName(p);
  const src = join(ROOT, 'bin', file);
  const name = `postext-cli-${p.name}`;
  const dir = join(OUT, name);
  mkdirSync(join(dir, 'bin'), { recursive: true });
  const exe = join(dir, 'bin', `postext${p.exe ? '.exe' : ''}`);
  copyFileSync(src, exe);
  chmodSync(exe, 0o755);
  writeFileSync(join(dir, 'package.json'), JSON.stringify({
    name,
    ...common,
    description: `The postext command line for ${p.os}-${p.cpu}${p.libc === 'musl' ? ' (musl)' : ''}: the executable postext-cli runs.`,
    os: [p.os],
    cpu: [p.cpu],
    ...(p.libc ? { libc: [p.libc] } : {}),
    files: ['bin'],
    preferUnplugged: true,
  }, null, 2) + '\n');
  writeFileSync(join(dir, 'README.md'), `# ${name}\n\nThe \`postext\` executable for ${p.os}-${p.cpu}. Install [postext-cli](https://www.npmjs.com/package/postext-cli) instead: it picks this package on this platform.\n`);
  optional[name] = version;
}

// The launcher: package.json without the workspace's scripts and dev tools.
const dir = join(OUT, 'postext-cli');
mkdirSync(join(dir, 'npm'), { recursive: true });
mkdirSync(join(dir, 'bin'), { recursive: true });
copyFileSync(join(ROOT, 'npm', 'postext.js'), join(dir, 'npm', 'postext.js'));
chmodSync(join(dir, 'npm', 'postext.js'), 0o755);
copyFileSync(join(ROOT, 'bin', 'readme.txt'), join(dir, 'bin', 'readme.txt'));
copyFileSync(join(ROOT, 'README.md'), join(dir, 'README.md'));
writeFileSync(join(dir, 'package.json'), JSON.stringify({
  name: pkg.name,
  ...common,
  description: pkg.description,
  keywords: pkg.keywords,
  type: 'module',
  bin: pkg.bin,
  files: pkg.files,
  optionalDependencies: optional,
}, null, 2) + '\n');
for (const name of Object.keys(optional)) publish(join(OUT, name));
publish(dir);
