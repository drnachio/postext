#!/usr/bin/env node
// Compresses `dist/types/defaultLabels.js` after `tsc` while keeping
// `src/types/defaultLabels.ts` readable in source (#2340).
//
// Encodes keys and values as `keys.join('\0') + '\x01' + values.join('\0')`,
// raw-DEFLATE level 9, base64. Decodes synchronously on module evaluation
// using `fflate`'s `inflateSync` + `strFromU8` and standard `atob` (works in
// both browsers and Node without `Buffer`).

import { writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { deflateRawSync } from 'node:zlib';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const TARGET = join(ROOT, 'dist/types/defaultLabels.js');

const mod = await import(`${pathToFileURL(TARGET).href}?t=${Date.now()}`);
const labels = mod.DEFAULT_LABELS;
if (!labels || typeof labels !== 'object') {
  throw new Error('compress-default-labels: DEFAULT_LABELS export missing in dist/types/defaultLabels.js');
}

const entries = Object.entries(labels);
const keys = [];
const values = [];
for (const [k, v] of entries) {
  if (typeof v !== 'string') {
    throw new Error(`compress-default-labels: non-string value for key "${k}"`);
  }
  if (k.includes('\0') || k.includes('\x01')) {
    throw new Error(`compress-default-labels: key "${k}" contains reserved delimiter`);
  }
  if (v.includes('\0') || v.includes('\x01')) {
    throw new Error(`compress-default-labels: value for "${k}" contains reserved delimiter`);
  }
  keys.push(k);
  values.push(v);
}

const payload = `${keys.join('\0')}\x01${values.join('\0')}`;
const compressed = deflateRawSync(Buffer.from(payload, 'utf8'), { level: 9 });
const encoded = compressed.toString('base64');

const out = [
  "import { inflateSync, strFromU8 } from 'fflate';",
  'function decodeDefaultLabels(data) {',
  '  const bin = atob(data);',
  '  const bytes = new Uint8Array(bin.length);',
  '  for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);',
  '  const text = strFromU8(inflateSync(bytes));',
  "  const split = text.indexOf('\\x01');",
  "  const keys = text.slice(0, split).split('\\0');",
  "  const values = text.slice(split + 1).split('\\0');",
  '  const out = {};',
  '  for (let i = 0; i < keys.length; i++) out[keys[i]] = values[i];',
  '  return out;',
  '}',
  `export const DEFAULT_LABELS = decodeDefaultLabels(${JSON.stringify(encoded)});`,
  '',
].join('\n');

writeFileSync(TARGET, out, 'utf8');
console.log(`dist/types/defaultLabels.js: ${(Buffer.byteLength(out, 'utf8') / 1024).toFixed(1)} KB (${entries.length} labels)`);
