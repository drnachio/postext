// Builds `apps/web/public/bundles/postext-guide.postext` (and syncs
// `packages/postext-sandbox/assets/postext-guide.postext`): the official
// 12-locale Postext Guide in one single self-contained `.postext` file.
//
// Source of truth: `guide/` (chapters in 12 languages, localized SVG diagrams,
// tables, covers, fonts, and layered configuration).
//
// Run from the repository root whenever `guide/` changes:
//   node docs/examples/open-guide/build-guide.mjs
//   node docs/examples/open-guide/build-guide.mjs --repack   # losslessly re-pack existing bundle

import { execFileSync } from 'node:child_process';
import { copyFileSync, cpSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { crc32, deflateRawSync } from 'node:zlib';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../../..');
const GUIDE_DIR = join(ROOT, 'guide');
const WEB_OUT = join(ROOT, 'apps/web/public/bundles/postext-guide.postext');
const SANDBOX_OUT = join(ROOT, 'packages/postext-sandbox/assets/postext-guide.postext');

const require = createRequire(join(ROOT, 'packages/postext-sandbox/package.json'));
const { unzipSync } = require('fflate');

const STORED_EXTENSIONS = new Set(['png', 'jpg', 'jpeg', 'webp', 'gif', 'woff2', 'mp4', 'm4v', 'webm', 'ogv', 'mov']);
const ZIP_UTF8_FLAG = 0x0800;
const DOS_DATE_1980_01_01 = 0x0021;
const ICC_MARKER = Buffer.from('ICC_PROFILE');

let jpegtranAvailable;

function hasJpegtran() {
  if (jpegtranAvailable !== undefined) return jpegtranAvailable;
  try {
    execFileSync('jpegtran', ['-version'], { stdio: 'ignore' });
    jpegtranAvailable = true;
  } catch (err) {
    jpegtranAvailable = err?.code !== 'ENOENT';
  }
  return jpegtranAvailable;
}

/** Losslessly re-encode a JPEG with `jpegtran` when available, preserving any
 *  embedded ICC profile and keeping the original bytes if not smaller. */
function optimizeJpegLossless(data) {
  if (!hasJpegtran()) return data;
  try {
    const copyMode = data.includes(ICC_MARKER) ? 'icc' : 'none';
    const out = execFileSync('jpegtran', ['-optimize', '-progressive', '-copy', copyMode], {
      input: data,
      maxBuffer: Math.max(10 * 1024 * 1024, data.length * 2),
      stdio: ['pipe', 'pipe', 'ignore'],
    });
    return out.length > 0 && out.length < data.length ? out : data;
  } catch {
    return data;
  }
}

function writeStandardZip(entries) {
  const localParts = [];
  const centralParts = [];
  let offset = 0;

  for (const { name, data, compressed, method, crc } of entries) {
    const nameBytes = Buffer.from(name, 'utf8');
    const local = Buffer.allocUnsafe(30);
    local.writeUInt32LE(0x04034b50, 0);
    local.writeUInt16LE(20, 4);
    local.writeUInt16LE(ZIP_UTF8_FLAG, 6);
    local.writeUInt16LE(method, 8);
    local.writeUInt16LE(0, 10);
    local.writeUInt16LE(DOS_DATE_1980_01_01, 12);
    local.writeUInt32LE(crc >>> 0, 14);
    local.writeUInt32LE(compressed.length, 18);
    local.writeUInt32LE(data.length, 22);
    local.writeUInt16LE(nameBytes.length, 26);
    local.writeUInt16LE(0, 28);
    localParts.push(local, nameBytes, compressed);

    const central = Buffer.allocUnsafe(46);
    central.writeUInt32LE(0x02014b50, 0);
    central.writeUInt16LE(20, 4);
    central.writeUInt16LE(20, 6);
    central.writeUInt16LE(ZIP_UTF8_FLAG, 8);
    central.writeUInt16LE(method, 10);
    central.writeUInt16LE(0, 12);
    central.writeUInt16LE(DOS_DATE_1980_01_01, 14);
    central.writeUInt32LE(crc >>> 0, 16);
    central.writeUInt32LE(compressed.length, 20);
    central.writeUInt32LE(data.length, 24);
    central.writeUInt16LE(nameBytes.length, 28);
    central.writeUInt16LE(0, 30);
    central.writeUInt16LE(0, 32);
    central.writeUInt16LE(0, 34);
    central.writeUInt16LE(0, 36);
    central.writeUInt32LE(0, 38);
    central.writeUInt32LE(offset, 42);
    centralParts.push(central, nameBytes);

    offset += local.length + nameBytes.length + compressed.length;
  }

  const centralDir = Buffer.concat(centralParts);
  const eocd = Buffer.allocUnsafe(22);
  eocd.writeUInt32LE(0x06054b50, 0);
  eocd.writeUInt16LE(0, 4);
  eocd.writeUInt16LE(0, 6);
  eocd.writeUInt16LE(entries.length, 8);
  eocd.writeUInt16LE(entries.length, 10);
  eocd.writeUInt32LE(centralDir.length, 12);
  eocd.writeUInt32LE(offset, 16);
  eocd.writeUInt16LE(0, 20);

  return Buffer.concat([...localParts, centralDir, eocd]);
}

/** Losslessly re-pack a `.postext` bundle: minifies `preset.json` and
 *  re-compresses DEFLATE entries with Node's zlib level 9 while keeping
 *  already-compressed binary assets stored (method 0). */
export function repackBundleZip(bundlePath) {
  const before = readFileSync(bundlePath);
  const raw = unzipSync(new Uint8Array(before.buffer, before.byteOffset, before.byteLength));
  const entries = [];

  for (const name of Object.keys(raw).sort()) {
    if (name.endsWith('/')) continue;
    let data = Buffer.from(raw[name]);
    if (name === 'preset.json') {
      data = Buffer.from(JSON.stringify(JSON.parse(data.toString('utf8'))), 'utf8');
    }
    const ext = name.split('.').pop()?.toLowerCase() ?? '';
    if (ext === 'jpg' || ext === 'jpeg') {
      data = optimizeJpegLossless(data);
    }
    let method = 0;
    let compressed = data;
    if (!STORED_EXTENSIONS.has(ext)) {
      const deflated = deflateRawSync(data, { level: 9 });
      if (deflated.length < data.length) {
        method = 8;
        compressed = deflated;
      }
    }
    entries.push({ name, data, compressed, method, crc: crc32(data) });
  }

  const after = writeStandardZip(entries);
  writeFileSync(bundlePath, after);
  console.log(`Repacked ${bundlePath}: ${before.length} -> ${after.length} bytes (-${before.length - after.length} bytes)`);
  return { before: before.length, after: after.length };
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  if (process.argv.includes('--repack')) {
    repackBundleZip(WEB_OUT);
    mkdirSync(dirname(SANDBOX_OUT), { recursive: true });
    copyFileSync(WEB_OUT, SANDBOX_OUT);
    console.log(`Synced ${SANDBOX_OUT}`);
  } else {
    execFileSync('python3', [join(GUIDE_DIR, 'build_illustrations.py'), '--all'], { stdio: 'inherit' });
    execFileSync('python3', [join(GUIDE_DIR, 'build_preset.py')], { stdio: 'inherit' });

    // Stage only bundle-runtime files (exclude build scripts and i18n source JSONs).
    const stage = mkdtempSync(join(tmpdir(), 'postext-guide-pack-'));
    try {
      copyFileSync(join(GUIDE_DIR, 'preset.json'), join(stage, 'preset.json'));
      for (const dir of ['chapters', 'resources', 'fonts']) {
        cpSync(join(GUIDE_DIR, dir), join(stage, dir), { recursive: true });
      }
      for (const name of readdirSync(GUIDE_DIR)) {
        if (/^cover\.[A-Za-z0-9-]+\.md$/.test(name)) {
          copyFileSync(join(GUIDE_DIR, name), join(stage, name));
        }
      }
      mkdirSync(dirname(WEB_OUT), { recursive: true });
      execFileSync('postext', ['pack', stage, '-o', WEB_OUT], { stdio: 'inherit' });
      repackBundleZip(WEB_OUT);
      mkdirSync(dirname(SANDBOX_OUT), { recursive: true });
      copyFileSync(WEB_OUT, SANDBOX_OUT);
      console.log(`Synced ${SANDBOX_OUT}`);
    } finally {
      rmSync(stage, { recursive: true, force: true });
    }
  }
}
