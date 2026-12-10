// Write the package version into src/version.ts, so the browser build can
// name its own copy of the packaged guide on the npm CDN. The release job
// runs this through `pnpm build` after it bumps package.json, and commits
// the file with it.
import { readFileSync, writeFileSync } from 'node:fs';

const { version } = JSON.parse(readFileSync(new URL('../package.json', import.meta.url), 'utf8'));
const file = new URL('../src/version.ts', import.meta.url);
const source = `/** The version of postext-sandbox, written by scripts/version.mjs. */\nexport const SANDBOX_VERSION = '${version}';\n`;
let current = '';
try { current = readFileSync(file, 'utf8'); } catch { /* first run */ }
if (current !== source) writeFileSync(file, source);
