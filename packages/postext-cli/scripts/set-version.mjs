// Called once per clean release checkout, before building or assembling the CLI.
import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const cli = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const version = process.argv[2];
if (!/^\d+\.\d+\.\d+$/.test(version)) throw new Error('expected a release version (X.Y.Z)');
const pkg = resolve(cli, 'package.json');
const manifest = resolve(cli, '../postext-rust/Cargo.toml');
const lock = resolve(cli, '../postext-rust/Cargo.lock');
const next = (file, pattern) => {
  const text = readFileSync(file, 'utf8');
  if (!pattern.test(text)) throw new Error(`no postext version in ${file}`);
  return text.replace(pattern, `$1"${version}"`);
};
const toml = next(manifest, /^(version = )"[^"]+"/m);
const locked = next(lock, /^(name = "postext"\r?\nversion = )"[^"]+"/m);
const info = JSON.parse(readFileSync(pkg, 'utf8'));
writeFileSync(manifest, toml);
writeFileSync(lock, locked);
writeFileSync(pkg, JSON.stringify({ ...info, version }, null, 2) + '\n');
