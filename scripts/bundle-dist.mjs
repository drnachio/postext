#!/usr/bin/env node
// Bundles internal ESM modules under a package's `dist/` directory with
// Rolldown shared chunks while preserving every public `package.json`
// `exports` entrypoint, sibling `.d.ts` declaration, worker/WASM asset URL,
// and bundler-ignore dynamic import (#2374).
//
//   node ../../scripts/bundle-dist.mjs dist [--keep math/mathjax.js ...]

import { existsSync } from 'node:fs';
import { mkdir, readdir, readFile, rm, writeFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { dirname, join, relative, resolve, sep } from 'node:path';

const require = createRequire(new URL('../packages/postext/package.json', import.meta.url));
const { rolldown } = require('rolldown');
const { minifySync } = require('rolldown/experimental');
const ts = require('typescript');

const MODULE_DOC_RE = /\/\*\*(?:(?!\*\/)[\s\S])*@module\b(?:(?!\*\/)[\s\S])*\*\//;
const BUNDLER_IGNORE_RE = /\/\*\s*(?:webpackIgnore|turbopackIgnore|@vite-ignore)\b/;
const RELATIVE_META_URL_RE = /new\s+URL\s*\(\s*(['"`])\.\.?\//;

function hasUseClientDirective(code) {
  let i = 0;
  const n = code.length;
  while (i < n) {
    const ch = code.charCodeAt(i);
    if (ch <= 32) {
      i++;
    } else if (ch === 47 && code.charCodeAt(i + 1) === 47) {
      const nl = code.indexOf('\n', i + 2);
      i = nl === -1 ? n : nl + 1;
    } else if (ch === 47 && code.charCodeAt(i + 1) === 42) {
      const end = code.indexOf('*/', i + 2);
      if (end === -1) return false;
      i = end + 2;
    } else {
      break;
    }
  }
  return code.startsWith("'use client'", i) || code.startsWith('"use client"', i);
}

function toPosix(p) {
  return p.split(sep).join('/');
}

function parseArgs(argv) {
  let dir = null;
  let graph = null;
  const keep = new Set(), pure = new Set();
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    if (arg === '--keep' || arg === '--pure') {
      const next = argv[++i];
      if (!next) throw new Error(`bundle-dist: ${arg} requires a relative path`);
      (arg === '--keep' ? keep : pure).add(next.replaceAll('\\', '/').replace(/^\.\//, ''));
    } else if (arg === '--graph') {
      graph = argv[++i];
      if (!graph) throw new Error('bundle-dist: --graph requires a path');
    } else if (arg.startsWith('-')) {
      throw new Error(`bundle-dist: unknown option ${arg}`);
    } else if (!dir) {
      dir = arg;
    } else {
      throw new Error(`bundle-dist: unexpected argument ${arg}`);
    }
  }
  if (!dir) throw new Error('usage: bundle-dist.mjs <dir> [--keep <relpath> ...] [--pure <relpath> ...]');
  return { dir: resolve(dir), keep, pure, graph };
}

async function collectJsFiles(dir) {
  const out = [];
  const stack = [dir];
  while (stack.length > 0) {
    const current = stack.pop();
    const entries = await readdir(current, { withFileTypes: true });
    for (const entry of entries) {
      const fullPath = join(current, entry.name);
      if (entry.isDirectory()) stack.push(fullPath);
      else if (entry.isFile() && entry.name.endsWith('.js')) out.push(fullPath);
    }
  }
  out.sort();
  return out;
}

function collectExportJsPaths(value, pkgDir, distDir, out) {
  if (typeof value === 'string') {
    if (!value.endsWith('.js') || value.includes('*')) return;
    const abs = resolve(pkgDir, value);
    const rel = toPosix(relative(distDir, abs));
    if (!rel.startsWith('..') && existsSync(abs)) out.add(rel);
    return;
  }
  if (value && typeof value === 'object') {
    for (const child of Object.values(value)) {
      collectExportJsPaths(child, pkgDir, distDir, out);
    }
  }
}

async function loadExportEntries(distDir) {
  const pkgJsonPath = resolve(distDir, '..', 'package.json');
  if (!existsSync(pkgJsonPath)) {
    throw new Error(`bundle-dist: missing package.json at ${pkgJsonPath}`);
  }
  const pkg = JSON.parse(await readFile(pkgJsonPath, 'utf8'));
  const pkgDir = dirname(pkgJsonPath);
  const entries = new Set();
  if (pkg.exports) collectExportJsPaths(pkg.exports, pkgDir, distDir, entries);
  for (const field of ['main', 'module']) {
    if (typeof pkg[field] === 'string') collectExportJsPaths(pkg[field], pkgDir, distDir, entries);
  }
  if (entries.size === 0) {
    throw new Error(`bundle-dist: no .js exports found in ${pkgJsonPath}`);
  }
  return entries;
}

function hasRelativeMetaUrl(source) {
  return source.includes('import.meta.url') && RELATIVE_META_URL_RE.test(source);
}

function collectRelativeImports(filePath, source, distDir) {
  const info = ts.preProcessFile(source, true, true);
  const targets = [];
  for (const { fileName } of info.importedFiles) {
    if (!fileName.startsWith('.')) continue;
    const resolved = resolve(dirname(filePath), fileName);
    const rel = toPosix(relative(distDir, resolved));
    if (!rel.startsWith('..') && rel.endsWith('.js') && existsSync(resolved)) {
      targets.push(rel);
    }
  }
  return targets;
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

const { dir: distDir, keep: explicitKeep, pure, graph } = parseArgs(process.argv.slice(2));
const exportEntries = await loadExportEntries(distDir);
const allJsFiles = await collectJsFiles(distDir);

// Protected files stay at their original path and are externalized from
// Rolldown chunks:
//   - explicit `--keep` paths (pre-bundled assets like MathJax / WOFF2)
//   - files with bundler-ignore comments (`webpackIgnore` / `turbopackIgnore` /
//     `@vite-ignore`), which Rolldown would otherwise constant-fold
//   - non-export internal files with relative `new URL('./…', import.meta.url)`
//     so worker/asset URLs are never hoisted into `_chunks/`
const keptRel = new Set(explicitKeep);
const verbatimRel = new Set(explicitKeep);
const sourceByRel = new Map();

for (const filePath of allJsFiles) {
  const rel = toPosix(relative(distDir, filePath));
  const source = await readFile(filePath, 'utf8');
  sourceByRel.set(rel, source);
  if (explicitKeep.has(rel)) continue;
  if (BUNDLER_IGNORE_RE.test(source)) {
    keptRel.add(rel);
    verbatimRel.add(rel);
  } else if (!exportEntries.has(rel) && hasRelativeMetaUrl(source)) {
    keptRel.add(rel);
  }
}

// Entrypoints for Rolldown: every `package.json` export plus every non-kept
// relative import target referenced by a kept file (emitted as tiny stubs
// sharing the same `_chunks/` instances).
const entryRel = new Set([...exportEntries].filter((rel) => !keptRel.has(rel)));
for (const rel of keptRel) {
  const source = sourceByRel.get(rel);
  if (!source) continue;
  for (const target of collectRelativeImports(join(distDir, rel), source, distDir)) {
    if (!keptRel.has(target)) entryRel.add(target);
  }
}

// Capture `/** @module */` headers and leading `'use client'` directives from
// entrypoints so JSR side-effect modules and React client entries keep them.
const moduleDocs = new Map();
const useClientEntries = new Set();
for (const rel of entryRel) {
  const source = sourceByRel.get(rel);
  const doc = source?.match(MODULE_DOC_RE)?.[0];
  if (doc) moduleDocs.set(rel, doc);
  if (source && hasUseClientDirective(source)) useClientEntries.add(rel);
}

const keptAbs = new Set([...keptRel].map((rel) => join(distDir, rel)));
const input = Object.fromEntries(
  [...entryRel].sort().map((rel) => [rel.replace(/\.js$/, ''), join(distDir, rel)]),
);

const beforeBytes = [...sourceByRel.values()].reduce((sum, src) => sum + Buffer.byteLength(src, 'utf8'), 0);

const build = await rolldown({
  input,
  // Only for modules whose initialization the caller has explicitly audited.
  // A live import of one of their exports still brings that module into the graph.
  treeshake: pure.size ? { moduleSideEffects: id => !pure.has(toPosix(relative(distDir, id))) } : undefined,
  plugins: [
    {
      name: 'postext-keep-external',
      resolveId(source, importer) {
        if (!importer || !source.startsWith('.')) return null;
        const target = resolve(dirname(importer), source);
        if (keptAbs.has(target)) return { id: target, external: true };
        return null;
      },
    },
  ],
  external(id) {
    if (keptAbs.has(id)) return true;
    return !id.startsWith('.') && !id.startsWith('/');
  },
  onwarn(warning, warn) {
    if (graph && warning.code === 'UNRESOLVED_IMPORT') throw new Error(warning.message);
    if (warning.code === 'CIRCULAR_DEPENDENCY') return;
    if (warning.code === 'MODULE_LEVEL_DIRECTIVE' && warning.message?.includes('"use client"')) return;
    warn(warning);
  },
});

const { output } = await build.generate({
  dir: distDir,
  format: 'esm',
  minify: true,
  comments: { legal: true, annotation: true },
  entryFileNames: '[name].js',
  chunkFileNames: '_chunks/[name]-[hash].js',
});
await build.close();

// Validate emitted chunks in memory before modifying `dist/`.
const emitted = new Map();
for (const item of output) {
  if (item.type !== 'chunk') continue;
  const rel = item.fileName.replaceAll('\\', '/');
  if (rel.startsWith('_chunks/')) {
    if (hasRelativeMetaUrl(item.code)) {
      throw new Error(`bundle-dist: relative import.meta.url was hoisted into ${rel}`);
    }
    if (BUNDLER_IGNORE_RE.test(item.code)) {
      throw new Error(`bundle-dist: bundler-ignore comment was bundled into ${rel}`);
    }
  }
  const doc = moduleDocs.get(rel);
  let code = doc && !item.code.includes(doc) ? `${doc}\n${item.code}` : item.code;
  if (useClientEntries.has(rel) && !hasUseClientDirective(code)) {
    code = `'use client';\n${code}`;
  }
  emitted.set(rel, code);
}

// Minify auto-kept files that do not have bundler-ignore comments.
const keptFinal = new Map();
for (const rel of keptRel) {
  const source = sourceByRel.get(rel);
  if (source === undefined) continue;
  if (verbatimRel.has(rel)) {
    keptFinal.set(rel, source);
    continue;
  }
  const doc = source.match(MODULE_DOC_RE)?.[0];
  const result = minifySync(join(distDir, rel), source, {
    module: true,
    compress: true,
    mangle: true,
    codegen: { legalComments: 'inline' },
  });
  if (result.errors.length > 0) {
    const details = result.errors.map((e) => e.message ?? String(e)).join('\n');
    throw new Error(`bundle-dist: failed to minify kept ${rel}:\n${details}`);
  }
  const out = doc && !result.code.includes(doc) ? `${doc}\n${result.code}` : result.code;
  keptFinal.set(rel, out);
}

// Replace old unbundled `.js` files with the bundled output.
for (const filePath of allJsFiles) {
  const rel = toPosix(relative(distDir, filePath));
  if (!keptRel.has(rel) && !emitted.has(rel)) {
    await rm(filePath, { force: true });
  }
}

for (const [rel, code] of emitted) {
  const fullPath = join(distDir, rel);
  await mkdir(dirname(fullPath), { recursive: true });
  await writeFile(fullPath, code, 'utf8');
}

for (const [rel, code] of keptFinal) {
  if (code !== sourceByRel.get(rel)) {
    await writeFile(join(distDir, rel), code, 'utf8');
  }
}

await pruneEmptyDirs(distDir, distDir);

// Record both shared chunks and verbatim files. An unused source file is
// not evidence of its absence from a published bundle.
if (graph) {
  const chunks = output.filter(i => i.type === 'chunk').map(i => [
    i.fileName,
    i.moduleIds.map(id => toPosix(relative(distDir, id))).sort(),
  ]);
  for (const rel of keptFinal.keys()) chunks.push([rel, [rel]]);
  // A re-export can put a file in moduleIds even when the file
  // contributes zero code. Retain the complete graph as well as a list
  // of modules that actually contributed code to the generated chunks.
  const rendered = new Set(keptFinal.keys());
  for (const chunk of output) {
    if (chunk.type !== 'chunk') continue;
    for (const [id, mod] of Object.entries(chunk.modules)) {
      if (mod.renderedLength !== 0) rendered.add(toPosix(relative(distDir, id)));
    }
  }
  await writeFile(graph, JSON.stringify({ chunks: Object.fromEntries(chunks), rendered: [...rendered].sort() }, null, 2));
}

let afterBytes = 0;
for (const code of emitted.values()) afterBytes += Buffer.byteLength(code, 'utf8');
for (const code of keptFinal.values()) afterBytes += Buffer.byteLength(code, 'utf8');
const pct = beforeBytes > 0 ? (((beforeBytes - afterBytes) / beforeBytes) * 100).toFixed(1) : '0.0';
const chunkCount = [...emitted.keys()].filter((rel) => rel.startsWith('_chunks/')).length;
console.log(
  `bundle-dist: ${allJsFiles.length} -> ${emitted.size + keptFinal.size} js ` +
  `(${entryRel.size} entries, ${chunkCount} chunks, ${keptFinal.size} kept, ` +
  `${(beforeBytes / 1024).toFixed(0)} KB -> ${(afterBytes / 1024).toFixed(0)} KB, -${pct}%)`,
);
