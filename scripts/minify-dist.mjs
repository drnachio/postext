#!/usr/bin/env node
// Minifies emitted `.js` files and slims internal `.d.ts` declaration files
// under a package's `dist/` directory.
//
// JavaScript (`.js`):
//   Uses Oxc/Rolldown's native minifier (`rolldown/experimental` `minifySync`),
//   leaving relative ESM import/export specifiers intact.
//   Preserves:
//     - `/** ... @module ... */` doc comments (needed by `.github/scripts/jsr-publish.mjs`
//       for side-effect modules whose `.d.ts` only contains `export {}`).
//     - `/*! ... */`, `@license`, and `@preserve` banners (`codegen.legalComments: 'inline'`).
//   Skips:
//     - Relative paths passed via `--skip <relpath>` (e.g. pre-minified bundles or
//       Emscripten glue).
//     - Files containing bundler ignore comments (`webpackIgnore`, `turbopackIgnore`,
//       `@vite-ignore`), because minification strips comments and constant-folds
//       dynamic `import(...)` specifiers (such as `node:fs/promises`) that browser
//       bundlers must leave alone.
//
// Declarations (`.d.ts`):
//   When the sibling `package.json` defines `exports` or `types`, prunes any
//   `.d.ts` file not reachable from those public entrypoints (plus `--skip`
//   `.d.ts` paths) via relative imports, re-exports, triple-slash references,
//   or inline `import("./...")` type expressions, and removes empty directories.
//   Preserves 100% of JSDoc comments in:
//     - Every `.d.ts` entrypoint listed in the sibling `package.json` `exports`.
//     - Public type definition trees (`types.d.ts` and `types/**`).
//     - Any file passed via `--skip <relpath>`.
//   For all other reachable internal `.d.ts` files, strips non-essential comments
//   and redundant blank lines using TypeScript's own scanner (`ts.createScanner`)
//   while preserving `/// <...>` directives, `/** ... @module ... */`,
//   `/*! ... */`, `@license`, `@preserve`, and `//# sourceMappingURL=`.
//
//   node ../../scripts/minify-dist.mjs dist [--dts-only] [--skip math/mathjax.js ...]

import { existsSync } from 'node:fs';
import { readdir, readFile, rm, writeFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { dirname, join, relative, resolve, sep } from 'node:path';

const require = createRequire(new URL('../packages/postext/package.json', import.meta.url));
const { minifySync } = require('rolldown/experimental');
const ts = require('typescript');

const MODULE_DOC_RE = /\/\*\*(?:(?!\*\/)[\s\S])*@module\b(?:(?!\*\/)[\s\S])*\*\//;
const LEGAL_COMMENT_RE = /^\/\*!|@(?:license|preserve)\b/;
const TRIPLE_SLASH_RE = /^\/\/\/\s*</;
const BUNDLER_IGNORE_RE = /\/\*\s*(?:webpackIgnore|turbopackIgnore|@vite-ignore)\b/;
const INLINE_IMPORT_RE = /\bimport\s*\(\s*(['"])(\.[^'"]+)\1\s*\)/g;
const MODULE_AUGMENT_RE = /\bdeclare\s+module\s+(['"])(\.[^'"]+)\1/g;

function parseArgs(argv) {
  let dir = null;
  let dtsOnly = false;
  const skip = new Set();
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    if (arg === '--dts-only') {
      dtsOnly = true;
    } else if (arg === '--skip') {
      const next = argv[++i];
      if (!next) throw new Error('minify-dist: --skip requires a relative path');
      skip.add(next.replaceAll('\\', '/').replace(/^\.\//, ''));
    } else if (arg.startsWith('-')) {
      throw new Error(`minify-dist: unknown option ${arg}`);
    } else if (!dir) {
      dir = arg;
    } else {
      throw new Error(`minify-dist: unexpected argument ${arg}`);
    }
  }
  if (!dir) throw new Error('usage: minify-dist.mjs <dir> [--dts-only] [--skip <relpath> ...]');
  return { dir: resolve(dir), dtsOnly, skip };
}

async function collectFiles(dir) {
  const jsFiles = [];
  const dtsFiles = [];
  const stack = [dir];
  while (stack.length > 0) {
    const current = stack.pop();
    const entries = await readdir(current, { withFileTypes: true });
    for (const entry of entries) {
      const fullPath = join(current, entry.name);
      if (entry.isDirectory()) {
        stack.push(fullPath);
      } else if (entry.isFile()) {
        if (entry.name.endsWith('.js')) jsFiles.push(fullPath);
        else if (entry.name.endsWith('.d.ts')) dtsFiles.push(fullPath);
      }
    }
  }
  jsFiles.sort();
  dtsFiles.sort();
  return { jsFiles, dtsFiles };
}

function collectExportDtsPaths(value, pkgDir, out) {
  if (typeof value === 'string') {
    if (value.includes('*')) return;
    if (value.endsWith('.d.ts')) {
      out.add(resolve(pkgDir, value));
    } else if (value.endsWith('.js')) {
      const sibling = resolve(pkgDir, value.replace(/\.js$/, '.d.ts'));
      if (existsSync(sibling)) out.add(sibling);
    }
    return;
  }
  if (value && typeof value === 'object') {
    for (const child of Object.values(value)) {
      collectExportDtsPaths(child, pkgDir, out);
    }
  }
}

async function loadPublicDtsSet(dir) {
  const pkgJsonPath = resolve(dir, '..', 'package.json');
  if (!existsSync(pkgJsonPath)) return null;
  const pkg = JSON.parse(await readFile(pkgJsonPath, 'utf8'));
  if (!pkg.exports && typeof pkg.types !== 'string') return null;
  const publicDts = new Set();
  if (pkg.exports) collectExportDtsPaths(pkg.exports, dirname(pkgJsonPath), publicDts);
  if (typeof pkg.types === 'string' && pkg.types.endsWith('.d.ts')) {
    publicDts.add(resolve(dirname(pkgJsonPath), pkg.types));
  }
  return publicDts;
}

function resolveRelativeDts(fromFile, spec, dtsSet) {
  if (!spec.startsWith('.')) return null;
  const base = resolve(dirname(fromFile), spec);
  if (dtsSet.has(base)) return base;
  if (/\.[cm]?js$/.test(base)) {
    const matched = base.replace(/\.([cm]?)js$/, '.d.$1ts');
    if (dtsSet.has(matched)) return matched;
    const dts = base.replace(/\.[cm]?js$/, '.d.ts');
    if (dtsSet.has(dts)) return dts;
  }
  for (const candidate of [`${base}.d.ts`, join(base, 'index.d.ts')]) {
    if (dtsSet.has(candidate)) return candidate;
  }
  return null;
}

async function findReachableDts(dtsFiles, publicDts, dir, skip) {
  const dtsSet = new Set(dtsFiles);
  const visited = new Set();
  const queue = [];
  const seed = (filePath) => {
    if (dtsSet.has(filePath) && !visited.has(filePath)) {
      visited.add(filePath);
      queue.push(filePath);
    }
  };
  for (const filePath of publicDts) seed(filePath);
  for (const rel of skip) {
    if (rel.endsWith('.d.ts')) seed(resolve(dir, rel));
  }
  if (visited.size === 0) return { reachable: dtsSet, sources: new Map() };

  const sources = new Map();
  while (queue.length > 0) {
    const current = queue.pop();
    const source = await readFile(current, 'utf8');
    sources.set(current, source);
    const info = ts.preProcessFile(source, true, true);
    const specs = new Set();
    for (const ref of info.importedFiles) specs.add(ref.fileName);
    for (const ref of info.referencedFiles) specs.add(ref.fileName);
    for (const ref of info.typeReferenceDirectives) specs.add(ref.fileName);
    for (const re of [INLINE_IMPORT_RE, MODULE_AUGMENT_RE]) {
      re.lastIndex = 0;
      let m;
      while ((m = re.exec(source)) !== null) specs.add(m[2]);
    }
    for (const spec of specs) {
      const target = resolveRelativeDts(current, spec, dtsSet);
      if (target && !visited.has(target)) {
        visited.add(target);
        queue.push(target);
      }
    }
  }
  return { reachable: visited, sources };
}

async function pruneEmptyDirs(dir, rootDir) {
  const entries = await readdir(dir, { withFileTypes: true });
  for (const entry of entries) {
    if (entry.isDirectory()) await pruneEmptyDirs(join(dir, entry.name), rootDir);
  }
  if (dir !== rootDir) {
    const remaining = await readdir(dir);
    if (remaining.length === 0) await rm(dir, { recursive: true, force: true });
  }
}

function isPublicDts(filePath, rel, publicDts) {
  if (rel === 'types.d.ts' || rel.startsWith('types/')) return true;
  if (publicDts) return publicDts.has(filePath);
  return rel === 'index.d.ts' || rel.endsWith('/index.d.ts');
}

function stripDtsComments(source) {
  const scanner = ts.createScanner(ts.ScriptTarget.Latest, false, ts.LanguageVariant.Standard, source);
  const out = [];
  const braceStack = [];
  let pendingWs = '';
  let hasContentOnLine = false;
  let lastEmittedChar = '';
  let strippedInlineComment = false;

  const emit = (text) => {
    if (!text) return;
    if (pendingWs) {
      out.push(pendingWs);
      pendingWs = '';
    } else if (
      strippedInlineComment &&
      lastEmittedChar &&
      !/[\s([{,;:]$/.test(lastEmittedChar) &&
      !/^[\s)\]},;:]/.test(text[0])
    ) {
      out.push(' ');
    }
    strippedInlineComment = false;
    out.push(text);
    hasContentOnLine = true;
    lastEmittedChar = text[text.length - 1];
  };

  let token = scanner.scan();
  while (token !== ts.SyntaxKind.EndOfFileToken) {
    const start = scanner.getTokenPos();
    const end = scanner.getTextPos();

    if (token === ts.SyntaxKind.WhitespaceTrivia) {
      pendingWs += source.slice(start, end);
    } else if (token === ts.SyntaxKind.NewLineTrivia) {
      pendingWs = '';
      strippedInlineComment = false;
      if (hasContentOnLine) {
        out.push('\n');
        hasContentOnLine = false;
        lastEmittedChar = '\n';
      }
    } else if (token === ts.SyntaxKind.SingleLineCommentTrivia) {
      const text = source.slice(start, end);
      if (TRIPLE_SLASH_RE.test(text) || text.startsWith('//# sourceMappingURL=')) {
        emit(text);
      }
    } else if (token === ts.SyntaxKind.MultiLineCommentTrivia) {
      const text = source.slice(start, end);
      if (LEGAL_COMMENT_RE.test(text) || MODULE_DOC_RE.test(text)) {
        emit(text);
      } else if (hasContentOnLine) {
        strippedInlineComment = true;
      }
    } else if (token === ts.SyntaxKind.TemplateHead) {
      braceStack.push(0);
      emit(source.slice(start, end));
    } else if (token === ts.SyntaxKind.OpenBraceToken) {
      if (braceStack.length > 0) braceStack[braceStack.length - 1]++;
      emit(source.slice(start, end));
    } else if (token === ts.SyntaxKind.CloseBraceToken) {
      if (braceStack.length > 0) {
        if (braceStack[braceStack.length - 1] === 0) {
          token = scanner.reScanTemplateToken(false);
          const tEnd = scanner.getTextPos();
          emit(source.slice(start, tEnd));
          if (token === ts.SyntaxKind.TemplateTail) braceStack.pop();
          token = scanner.scan();
          continue;
        }
        braceStack[braceStack.length - 1]--;
      }
      emit(source.slice(start, end));
    } else {
      emit(source.slice(start, end));
    }

    token = scanner.scan();
  }

  if (out.length === 0) return '';
  if (out[out.length - 1] !== '\n') out.push('\n');
  return out.join('');
}

const { dir, dtsOnly, skip } = parseArgs(process.argv.slice(2));
const { jsFiles, dtsFiles } = await collectFiles(dir);
const publicDts = await loadPublicDtsSet(dir);

let jsMinified = 0;
let jsSkipped = 0;
let jsBeforeBytes = 0;
let jsAfterBytes = 0;

if (!dtsOnly) for (const filePath of jsFiles) {
  const rel = relative(dir, filePath).split(sep).join('/');
  if (skip.has(rel)) {
    jsSkipped++;
    continue;
  }

  const source = await readFile(filePath, 'utf8');
  if (BUNDLER_IGNORE_RE.test(source)) {
    jsSkipped++;
    continue;
  }

  const moduleDoc = source.match(MODULE_DOC_RE)?.[0];
  const result = minifySync(filePath, source, {
    module: true,
    compress: true,
    mangle: true,
    codegen: { legalComments: 'inline' },
  });

  if (result.errors.length > 0) {
    const details = result.errors.map((e) => e.message ?? String(e)).join('\n');
    throw new Error(`minify-dist: failed to minify ${rel}:\n${details}`);
  }

  const out = moduleDoc && !result.code.includes(moduleDoc)
    ? `${moduleDoc}\n${result.code}`
    : result.code;

  jsBeforeBytes += Buffer.byteLength(source, 'utf8');
  jsAfterBytes += Buffer.byteLength(out, 'utf8');
  await writeFile(filePath, out, 'utf8');
  jsMinified++;
}

let dtsSlimmed = 0;
let dtsKept = 0;
let dtsPruned = 0;
let dtsBeforeBytes = 0;
let dtsAfterBytes = 0;

let activeDtsFiles = dtsFiles;
let dtsSources = new Map();
if (publicDts && publicDts.size > 0 && dtsFiles.length > 0) {
  const { reachable, sources } = await findReachableDts(dtsFiles, publicDts, dir, skip);
  dtsSources = sources;
  activeDtsFiles = [];
  for (const filePath of dtsFiles) {
    if (reachable.has(filePath)) {
      activeDtsFiles.push(filePath);
    } else {
      await rm(filePath, { force: true });
      dtsPruned++;
    }
  }
  if (dtsPruned > 0) await pruneEmptyDirs(dir, dir);
}

for (const filePath of activeDtsFiles) {
  const rel = relative(dir, filePath).split(sep).join('/');
  if (skip.has(rel) || isPublicDts(filePath, rel, publicDts)) {
    dtsKept++;
    continue;
  }

  const source = dtsSources.get(filePath) ?? await readFile(filePath, 'utf8');
  const out = stripDtsComments(source);
  const before = Buffer.byteLength(source, 'utf8');
  const after = Buffer.byteLength(out, 'utf8');
  dtsBeforeBytes += before;
  dtsAfterBytes += after;
  if (out !== source) {
    await writeFile(filePath, out, 'utf8');
  }
  dtsSlimmed++;
}

const jsPct = jsBeforeBytes > 0 ? (((jsBeforeBytes - jsAfterBytes) / jsBeforeBytes) * 100).toFixed(1) : '0.0';
const dtsPct = dtsBeforeBytes > 0 ? (((dtsBeforeBytes - dtsAfterBytes) / dtsBeforeBytes) * 100).toFixed(1) : '0.0';
console.log(
  `minify-dist: ${jsMinified} js minified (${jsSkipped} skipped, ${(jsBeforeBytes / 1024).toFixed(0)} KB -> ${(jsAfterBytes / 1024).toFixed(0)} KB, -${jsPct}%), ` +
  `${dtsSlimmed} d.ts slimmed (${dtsKept} public kept, ${dtsPruned} pruned, ${(dtsBeforeBytes / 1024).toFixed(0)} KB -> ${(dtsAfterBytes / 1024).toFixed(0)} KB, -${dtsPct}%)`,
);
