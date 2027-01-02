// Publish the libraries on JSR (#1417), run after they are built. JSR gets
// what npm gets, each package's `dist` and the other files of its `files`:
// the sources alone would lack what the build makes (the MathJax bundle, the
// WOFF2 decoder, the embedded CSL styles).
//
// Everything JSR needs that npm does not is written into a temporary copy,
// so there is no second manifest to keep in sync:
//   - a `deno.json` per package, from its `package.json`;
//   - `@ts-self-types` at the top of each module, naming its `.d.ts`;
//   - no `/// <reference lib>`, which JSR refuses;
//   - the module doc of an entry that only has side effects, which `tsc` leaves
//     out of its empty declaration file.
//
// A version already on JSR is left alone, so a rerun is safe. Plain Node, no
// dependencies, and `deno` on the PATH. `--dry-run` publishes nothing.
//
//   node .github/scripts/jsr-publish.mjs [--dry-run]

import { execFileSync } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { basename, dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { deflateRawSync } from 'node:zlib';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..', '..');
const dryRun = process.argv.includes('--dry-run');
const MAX_BYTES = 20_000_000;

/** Ship the same engine as npm within JSR's unpacked package quota. */
function compressEngine(to) {
  const dir = join(to, 'dist/knuthPlass/wasm');
  const source = join(dir, 'source.js');
  let code = readFileSync(source, 'utf8');
  for (const asset of ['postext.wasm', 'postext-writers.wasm']) {
    const wasm = join(dir, asset);
    if (!code.includes('./' + asset)) throw new Error(`missing WASM asset URL for ${asset}`);
    writeFileSync(wasm + '.deflate', deflateRawSync(readFileSync(wasm), { level: 9 }));
    code = code.replaceAll('./' + asset, './' + asset + '.deflate');
    rmSync(wasm);
  }
  writeFileSync(source, code);
}

// npm name → JSR name
const PACKAGES = {
  postext: '@postext/postext',
  'postext-pdf': '@postext/pdf',
  'postext-epub': '@postext/epub',
  'postext-folio': '@postext/folio',
  'postext-citeproc': '@postext/citeproc',
  'postext-scorm': '@postext/scorm',
  'postext-idml': '@postext/idml',
  'postext-viewer': '@postext/viewer',
  'postext-sandbox': '@postext/sandbox',
};

const manifests = Object.fromEntries(
  Object.keys(PACKAGES).map((name) => [name, JSON.parse(readFileSync(join(ROOT, 'packages', name, 'package.json'), 'utf8'))]),
);

/** The modules a package exports, without the ones JSR has no use for: the
 *  manifest itself, wildcards (the ICC profiles), which JSR refuses, and
 *  files that are not modules, such as stylesheets and the Sandbox's guide
 *  bundle (they still ship with the package). */
function moduleExports(pkg) {
  const out = {};
  for (const [key, value] of Object.entries(pkg.exports)) {
    const target = typeof value === 'string' ? value : value.default;
    if (key === './package.json' || key.includes('*') || !target.endsWith('.js')) continue;
    out[key] = target;
  }
  return out;
}

function installedMajor(dir, name) {
  const { version } = JSON.parse(readFileSync(join(dir, 'node_modules', name, 'package.json'), 'utf8'));
  return version.split('.')[0];
}

/** The import map of a package: its dependencies and peers, the other
 *  libraries from JSR (two copies of `postext` would not share its state),
 *  the rest from npm. */
function importMap(pkg, dir) {
  const imports = {};
  for (const [name, range] of Object.entries({ ...pkg.dependencies, ...pkg.peerDependencies })) {
    const sibling = PACKAGES[name];
    if (sibling) {
      // Every package is released at one version (#1952): a sibling is the
      // release this one was built with, patches included.
      const at = `jsr:${sibling}@~${manifests[name].version}`;
      for (const key of Object.keys(moduleExports(manifests[name]))) {
        imports[name + key.slice(1)] = at + key.slice(1);
      }
    } else {
      // A specifier takes no `>=`, which is how the peers state their floor,
      // and JSR refuses `*`: the major version the repository tests with.
      const version = range.startsWith('>=') ? `${installedMajor(dir, name)}.x` : range;
      imports[name] = `npm:${name}@${version}`;
      imports[`${name}/`] = `npm:/${name}@${version}/`;
    }
  }
  return imports;
}

/** Tests, benches and source maps stay out: npm's `files` carries them along
 *  with `dist` (unless it excludes them, a `!` entry), and JSR takes 20 MB
 *  per version. */
function shipped(path) {
  const name = basename(path);
  return !['__tests__', '__bench__', '__fixtures__'].includes(name) && !name.endsWith('.map') && !name.includes('.test.') && !name.includes('.harness.')
    // HarfBuzz's subsetter (667 KB, the static instances of a variable font,
    // #2015) would take the engine past JSR's 20 MB: from JSR it is loaded
    // where the package's code looks next, jsDelivr or esm.sh.
    && name !== 'harfbuzz-subset.wasm';
}

/** The engine's JavaScript without its comments: the documentation ships in
 *  the `.d.ts` files, and the comments alone would take a package past JSR's
 *  20 MB. Most emitted `.js` files are already minified by `minify-dist.mjs`
 *  (leaving only `@module` and `/*!` legal banners); skip reprinting them
 *  through TypeScript, which would undo minification and add ~2 MB back.
 *  Non-minified files (e.g. those skipped for bundler-ignore comments) still
 *  have their comments stripped when doing so shrinks the file. */
const ts = createRequire(join(ROOT, 'packages/postext/package.json'))('typescript');
const MODULE_DOC_RE = /\/\*\*(?:(?!\*\/)[\s\S])*@module\s*\*\//;
const COMMENT_LINE_RE = /^\s*(?:\/\/|\/\*(?!!))/m;
function withoutComments(text, file) {
  const cleaned = text.replace(/^\/\/# sourceMappingURL=.*$/m, '');
  const moduleDoc = cleaned.match(MODULE_DOC_RE)?.[0];
  const probe = moduleDoc ? cleaned.replace(moduleDoc, '') : cleaned;
  if (!COMMENT_LINE_RE.test(probe)) return cleaned;
  const out = ts.transpileModule(cleaned, {
    fileName: basename(file),
    compilerOptions: { allowJs: true, removeComments: true, target: ts.ScriptTarget.ESNext, module: ts.ModuleKind.ESNext, sourceMap: false },
  }).outputText.replace(/^\/\/# sourceMappingURL=.*$/m, '');
  const candidate = moduleDoc ? `${moduleDoc}\n${out}` : out;
  return candidate.length < cleaned.length ? candidate : cleaned;
}

/** Rewrite relative `.js` specifiers in a staged `.d.ts` file to `.d.ts`
 *  when the `.js` module was bundled into shared chunks and only its `.d.ts`
 *  exists on disk. TypeScript resolves `.js` → `.d.ts` automatically, while
 *  JSR's server-side `deno_doc` generator requires the referenced file to exist. */
function rewriteDtsSpecifiers(text, file) {
  const sf = ts.createSourceFile(basename(file), text, ts.ScriptTarget.Latest, false, ts.ScriptKind.TS);
  const replacements = [];
  const visit = (node) => {
    let literal = null;
    if ((ts.isImportDeclaration(node) || ts.isExportDeclaration(node)) && node.moduleSpecifier && ts.isStringLiteral(node.moduleSpecifier)) {
      literal = node.moduleSpecifier;
    } else if (ts.isImportTypeNode(node) && ts.isLiteralTypeNode(node.argument) && ts.isStringLiteral(node.argument.literal)) {
      literal = node.argument.literal;
    } else if (ts.isModuleDeclaration(node) && ts.isStringLiteral(node.name)) {
      literal = node.name;
    } else if (ts.isExternalModuleReference(node) && ts.isStringLiteral(node.expression)) {
      literal = node.expression;
    }
    if (literal && literal.text.startsWith('.') && literal.text.endsWith('.js')) {
      const targetJs = join(dirname(file), literal.text);
      const targetDts = targetJs.replace(/\.js$/, '.d.ts');
      if (!existsSync(targetJs) && existsSync(targetDts)) {
        replacements.push([literal.getStart(sf) + 1, literal.getEnd() - 1, literal.text.replace(/\.js$/, '.d.ts')]);
      }
    }
    ts.forEachChild(node, visit);
  };
  visit(sf);
  if (replacements.length === 0) return text;
  replacements.sort((a, b) => b[0] - a[0]);
  let out = text;
  for (const [start, end, next] of replacements) {
    out = out.slice(0, start) + next + out.slice(end);
  }
  return out;
}

/** Ready one file for JSR, in place. JSR refuses a package whose types
 *  widen the global scope (`declare global`) only once the upload is on
 *  the server, which a dry run does not reach: fail here instead. */
function prepare(file) {
  if (!/\.(js|d\.ts)$/.test(file)) return;
  if (file.endsWith('.d.ts') && /^\s*declare global\b/m.test(readFileSync(file, 'utf8'))) {
    throw new Error(`${file}: \`declare global\` is not allowed on JSR; type the global locally instead`);
  }
  let text = readFileSync(file, 'utf8').replace(/^\/\/\/ <reference lib="[^"]*" \/>\r?\n/m, '');
  if (file.endsWith('.js')) text = withoutComments(text, file);
  if (file.endsWith('.d.ts')) text = rewriteDtsSpecifiers(text, file);
  text = text.replace(/^\/\/# sourceMappingURL=.*$/m, '');
  if (file.endsWith('.d.ts') && /^export \{\};\s*$/.test(text)) {
    const siblingJs = file.replace(/\.d\.ts$/, '.js');
    const doc = existsSync(siblingJs)
      ? readFileSync(siblingJs, 'utf8').match(/\/\*\*(?:(?!\*\/)[\s\S])*@module\s*\*\//)
      : null;
    if (doc) text = `${doc[0]}\n${text}`;
  }
  const types = file.replace(/\.js$/, '.d.ts');
  if (file.endsWith('.js') && existsSync(types)) {
    text = `/* @ts-self-types="./${basename(types)}" */\n${text}`;
  }
  writeFileSync(file, text);
}

/** Ready every file of a folder; its size in bytes once they are ready. */
function prepareAll(dir) {
  let bytes = 0;
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) {
      bytes += prepareAll(path);
    } else {
      prepare(path);
      bytes += statSync(path).size;
    }
  }
  return bytes;
}

execFileSync(process.execPath, [join(ROOT, 'packages/postext/scripts/engine-package.mjs'), '--verify'], { stdio: 'inherit' });
const stage = mkdtempSync(join(tmpdir(), 'postext-jsr-'));
try {
  for (const [name, jsrName] of Object.entries(PACKAGES)) {
    const pkg = manifests[name];
    const from = join(ROOT, 'packages', name);
    const to = join(stage, name);
    mkdirSync(to);
    if (!existsSync(join(from, 'dist'))) throw new Error(`Missing ${from}/dist: run the build first`);
    // `!` entries only take files out, which `shipped` does here.
    for (const entry of [...pkg.files.filter((f) => !f.startsWith('!')), 'README.md']) {
      // ICC files have no JSR wildcard export. Carry them once, with the
      // PDF package. The npm subpaths and public profile URLs stay the same.
      if (name === 'postext' && entry === 'icc') continue;
      cpSync(join(from, entry), join(to, entry), { recursive: true, filter: shipped });
    }
    if (name === 'postext') compressEngine(to);
    if (name === 'postext-pdf') cpSync(join(ROOT, 'packages/postext/icc'), join(to, 'icc'), { recursive: true });
    const bytes = prepareAll(to);
    writeFileSync(join(to, 'deno.json'), JSON.stringify({
      name: jsrName,
      version: pkg.version,
      license: pkg.license,
      exports: moduleExports(pkg),
      imports: importMap(pkg, from),
    }, null, 2));
    const size = bytes + statSync(join(to, 'deno.json')).size;
    console.log(`${jsrName}@${pkg.version}: ${size} bytes`);
    if (size >= MAX_BYTES) throw new Error(`${jsrName} is past JSR's 20 MB: ask quotas@jsr.io for more`);
    if (name === 'postext') {
      // Exercise the packaged session with the same permissions as a
      // cached JSR import. Only the local copy of the modules needs read access.
      execFileSync('deno', ['run', '--no-config', '--no-prompt', '--cached-only', '--no-check',
        '--allow-read=./dist/knuthPlass/wasm', '-'], { cwd: to, stdio: ['pipe', 'inherit', 'inherit'], input: `
        import { compile, compileSync, compileWriters } from './dist/knuthPlass/wasm/source.js';
        import { SessionLibrary } from './dist/session/index.js';
        const writers = await compileWriters();
        for (const module of [compileSync(), await compile()]) {
          const instance = await WebAssembly.instantiate(module, {});
          if (instance.exports.px_version() !== 1 || typeof instance.exports.lb_break !== 'function') {
            throw new Error('incomplete JSR engine');
          }
          await WebAssembly.instantiate(writers, { primary: instance.exports });
          instance.exports.px_writers_linked();
        }
        const session = (await SessionLibrary.fromPackage()).session();
        try {
          session.bundledFonts();
          session.open('# JSR');
          if (session.compose().pages !== 1) throw new Error('incomplete JSR session');
        } finally {
          session.close();
        }
      ` });
    }
  }
  writeFileSync(join(stage, 'deno.json'), JSON.stringify({ workspace: Object.keys(PACKAGES).map((name) => `./${name}`) }, null, 2));

  // `--no-check`: `tsc` has already checked these types, against the DOM
  // library Deno's own check would not load.
  const args = ['publish', '--no-check', '--allow-dirty', ...(dryRun ? ['--dry-run'] : [])];
  console.log(`deno ${args.join(' ')}  (${stage})`);
  execFileSync('deno', args, { cwd: stage, stdio: 'inherit' });
} finally {
  rmSync(stage, { recursive: true, force: true });
}
