#!/usr/bin/env node
// Minifies every emitted `.js` file under a package's `dist/` directory using
// Oxc/Rolldown's native minifier (`rolldown/experimental` `minifySync`), leaving
// sibling `.d.ts` declarations and relative ESM import/export specifiers intact.
//
// Preserves:
//   - `/** ... @module ... */` doc comments (needed by `.github/scripts/jsr-publish.mjs`
//     for side-effect modules whose `.d.ts` only contains `export {}`).
//   - `/*! ... */`, `@license`, and `@preserve` banners (`codegen.legalComments: 'inline'`).
//
// Skips:
//   - Relative paths passed via `--skip <relpath>` (e.g. pre-minified bundles or
//     Emscripten glue).
//   - Files containing bundler ignore comments (`webpackIgnore`, `turbopackIgnore`,
//     `@vite-ignore`), because minification strips comments and constant-folds
//     dynamic `import(...)` specifiers (such as `node:fs/promises`) that browser
//     bundlers must leave alone.
//
//   node ../../scripts/minify-dist.mjs dist [--skip math/mathjax.js ...]

import { readdir, readFile, writeFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { join, relative, resolve, sep } from 'node:path';

const require = createRequire(new URL('../packages/postext/package.json', import.meta.url));
const { minifySync } = require('rolldown/experimental');

const MODULE_DOC_RE = /\/\*\*(?:(?!\*\/)[\s\S])*@module\b(?:(?!\*\/)[\s\S])*\*\//;
const BUNDLER_IGNORE_RE = /\/\*\s*(?:webpackIgnore|turbopackIgnore|@vite-ignore)\b/;

function parseArgs(argv) {
  let dir = null;
  const skip = new Set();
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    if (arg === '--skip') {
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
  if (!dir) throw new Error('usage: minify-dist.mjs <dir> [--skip <relpath> ...]');
  return { dir: resolve(dir), skip };
}

async function collectJsFiles(dir) {
  const files = [];
  const stack = [dir];
  while (stack.length > 0) {
    const current = stack.pop();
    const entries = await readdir(current, { withFileTypes: true });
    for (const entry of entries) {
      const fullPath = join(current, entry.name);
      if (entry.isDirectory()) {
        stack.push(fullPath);
      } else if (entry.isFile() && entry.name.endsWith('.js')) {
        files.push(fullPath);
      }
    }
  }
  files.sort();
  return files;
}

const { dir, skip } = parseArgs(process.argv.slice(2));
const files = await collectJsFiles(dir);

let minified = 0;
let skipped = 0;
let beforeBytes = 0;
let afterBytes = 0;

for (const filePath of files) {
  const rel = relative(dir, filePath).split(sep).join('/');
  if (skip.has(rel)) {
    skipped++;
    continue;
  }

  const source = await readFile(filePath, 'utf8');
  if (BUNDLER_IGNORE_RE.test(source)) {
    skipped++;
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

  beforeBytes += Buffer.byteLength(source, 'utf8');
  afterBytes += Buffer.byteLength(out, 'utf8');
  await writeFile(filePath, out, 'utf8');
  minified++;
}

const pct = beforeBytes > 0 ? (((beforeBytes - afterBytes) / beforeBytes) * 100).toFixed(1) : '0.0';
console.log(
  `minify-dist: ${minified} minified, ${skipped} skipped, ${(beforeBytes / 1024).toFixed(0)} KB -> ${(afterBytes / 1024).toFixed(0)} KB (-${pct}%)`,
);
