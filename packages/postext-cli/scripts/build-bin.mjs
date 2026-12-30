// Build the standalone Rust command. Node orchestrates the build only.
//   node scripts/build-bin.mjs [--current | TARGET ...] [--glibc-2.27]
//   node scripts/build-bin.mjs --assemble   # after all six native smoke tests
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { copyFileSync, mkdirSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { fileName, PLATFORMS } from './targets.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const rust = resolve(root, '../../rust');
const sdk = resolve(root, '../postext-rust');
const bin = join(root, 'bin');
const metadata = join(bin, 'build');
const pkg = JSON.parse(readFileSync(join(root, 'package.json'), 'utf8'));
const manifest = join(sdk, 'Cargo.toml');
const version = /^version = "([^"]+)"/m.exec(readFileSync(manifest, 'utf8'))?.[1];
if (!version || version !== pkg.version) throw new Error(`CLI ${pkg.version} and Rust SDK ${version} must match`);
const sha = (name) => createHash('sha256').update(readFileSync(join(bin, name))).digest('hex');
const description = (target) => ({ version, triple: target.triple, sha256: sha(fileName(target)) });
const record = (target) => join(metadata, target.name + '.json');

function build(target, host, glibc) {
  const name = fileName(target);
  const targetDir = resolve(rust, process.env.CARGO_TARGET_DIR || join(sdk, 'target'));
  // Keep the SDK's own release profile intact. The binary includes the writers,
  // font downloader, scores, ICC profiles and default fonts in every build.
  const env = {
    ...process.env, CARGO_TARGET_DIR: targetDir, CARGO_INCREMENTAL: '0',
    CARGO_PROFILE_RELEASE_LTO: 'thin', CARGO_PROFILE_RELEASE_CODEGEN_UNITS: '1',
    CARGO_PROFILE_RELEASE_STRIP: 'symbols', CARGO_PROFILE_RELEASE_PANIC: 'abort',
  };
  if (glibc && target.libc !== 'glibc') throw new Error('--glibc-2.27 requires a GNU Linux target');
  const triple = target.triple + (glibc ? '.2.27' : '');
  const explicit = glibc || host !== target.triple;
  rmSync(record(target), { force: true });
  execFileSync('cargo', [
    glibc ? 'zigbuild' : 'build', '--manifest-path', manifest, '--release', '--locked', '--features', 'cli', '--bin', 'postext-native',
    ...(explicit ? ['--target', triple] : []),
  ], { cwd: rust, env, stdio: 'inherit' });
  const exe = join(targetDir, explicit ? target.triple : '', 'release', `postext-native${target.exe ? '.exe' : ''}`);
  if (host === target.triple) {
    const actual = execFileSync(exe, ['--version'], { encoding: 'utf8' }).trim();
    if (!actual.startsWith(`postext ${version} (engine ${version}, native `)) throw new Error(`unexpected executable: ${actual}`);
  }
  copyFileSync(exe, join(bin, name));
  writeFileSync(record(target), JSON.stringify(description(target)) + '\n');
  console.log(`${name}  ${statSync(exe).size} bytes`);
}

function assemble(targets) {
  const checksums = targets.map((target) => {
    const name = fileName(target);
    const built = JSON.parse(readFileSync(record(target), 'utf8'));
    const expected = description(target);
    for (const key of Object.keys(expected)) {
      if (built[key] !== expected[key]) throw new Error(`${name} has a different ${key}`);
    }
    return `${expected.sha256}  ${name}`;
  });
  writeFileSync(join(bin, 'SHA256SUMS'), checksums.sort().join('\n') + '\n');
  writeFileSync(join(bin, 'readme.txt'), readme(version));
}

const args = process.argv.slice(2);
mkdirSync(metadata, { recursive: true });
if (args.length === 1 && args[0] === '--assemble') {
  assemble(PLATFORMS);
} else {
  const host = /^host: (.+)$/m.exec(execFileSync('rustc', ['-vV'], { cwd: rust, encoding: 'utf8' }))?.[1].trim();
  const names = args.filter((arg) => arg !== '--glibc-2.27');
  const targets = (names.length ? names : ['--current']).map((name) => {
    const target = PLATFORMS.find((t) => name === '--current' ? t.triple === host : t.name === name);
    if (!target) throw new Error(`unknown CLI target ${name} (host ${host})`);
    return target;
  });
  for (const target of new Set(targets)) build(target, host, args.includes('--glibc-2.27'));
  // Never pick up old binaries from another checkout or a previous release.
  assemble([...new Set(targets)]);
}

/** bin/readme.txt: what each file is, where to get it, how to run it. */
export function readme(version) {
  const base = 'https://github.com/drnachio/postext/releases';
  const rows = PLATFORMS.map((t) => `  ${fileName(t).padEnd(28)} ${t.label}`);
  return `postext command line ${version}
${'='.repeat(`postext command line ${version}`.length)}

Each file contains the Rust engine, the PDF, EPUB, HTML and Word writers,
the page painter, default fonts and print colour profiles. Run it directly
without Node.js, Bun or a browser.

Executables
-----------

${rows.join('\n')}

Download the latest (every release of postext publishes them):

  ${base}/latest/download/<file>

  e.g. ${base}/latest/download/postext-linux-x64

or a given version: ${base}/tag/v${version}
SHA256SUMS lists the checksum of each file.

Install
-------

With Homebrew (macOS, Linux):

  brew install drnachio/postext/postext

With Scoop (Windows):

  scoop bucket add postext https://github.com/drnachio/scoop-postext
  scoop install postext

Or download the file yourself.

Linux and macOS:

  curl -fL -o postext ${base}/latest/download/postext-linux-x64
  chmod +x postext
  ./postext                       # prints the help
  sudo mv postext /usr/local/bin  # optional: run it from anywhere

Use the glibc build for glibc 2.27 or later and the musl build for Alpine.

macOS: a file downloaded with a browser is quarantined; clear the flag once:

  xattr -d com.apple.quarantine postext-macos-arm64

Windows (PowerShell):

  Invoke-WebRequest ${base}/latest/download/postext-windows-x64.exe -OutFile postext.exe
  .\\postext.exe

With Node.js installed, \`npx postext-cli\` downloads and runs the right one.

Use
---

  postext                                   help
  postext help <command>                    options of a command
  postext pdf book.postext -o book.pdf      PDF
  postext html book.postext -o book.html    HTML (one self-contained file)
  postext epub book.postext -o book.epub    EPUB 3
  postext image book.postext --page 1 -o p1.png        one page as an image
  postext images book.postext -o pages/ --dpi 100      every page
  postext docx book.postext -o book.docx    Word
  postext import-docx draft.docx -o draft/  Word to a postext book
  postext pack book/ -o book.postext        folder (or Markdown files) to a bundle
  postext unpack book.postext -o book/      bundle to a folder
  postext info book.postext                 chapters, fonts, resources
  postext check book.postext --json         problems, as JSON for scripts and agents
  postext build book/ --pdf b.pdf --html b.html --watch   several outputs, rebuild on change

A book is a .postext file, an unpacked folder with its preset.json, or loose
Markdown files (one chapter each) with --config, --resources and --fonts.
Fonts the book does not carry are looked up in --font-dir folders, then
downloaded once from Google Fonts into ~/.cache/postext (--offline never
downloads).

Exit codes: 0 done, 1 failed, 2 wrong usage, 3 check found problems.

Docs: https://postext.dev/docs · Source: https://github.com/drnachio/postext
`;
}
