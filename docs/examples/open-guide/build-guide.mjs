// Builds `apps/web/public/bundles/postext-guide.postext` (and syncs
// `packages/postext-sandbox/assets/postext-guide.postext`): the official
// 12-locale Postext Guide in one single self-contained `.postext` file.
//
// Source of truth: `guide/` (chapters in 12 languages, localized SVG diagrams,
// tables, covers, fonts, and layered configuration).
//
// Run from the repository root whenever `guide/` changes:
//   node docs/examples/open-guide/build-guide.mjs

import { execFileSync } from 'node:child_process';
import { copyFileSync, cpSync, mkdirSync, mkdtempSync, readdirSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../../..');
const GUIDE_DIR = join(ROOT, 'guide');
const WEB_OUT = join(ROOT, 'apps/web/public/bundles/postext-guide.postext');
const SANDBOX_OUT = join(ROOT, 'packages/postext-sandbox/assets/postext-guide.postext');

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
  mkdirSync(dirname(SANDBOX_OUT), { recursive: true });
  copyFileSync(WEB_OUT, SANDBOX_OUT);
  console.log(`Synced ${SANDBOX_OUT}`);
} finally {
  rmSync(stage, { recursive: true, force: true });
}
