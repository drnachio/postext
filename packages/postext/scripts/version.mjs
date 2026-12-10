// Write the package version into src/version.ts, so code that runs where no
// package.json can be read (a browser loading the engine from a CDN) can
// tell which engine it has. The release job runs this through `pnpm build`
// after it bumps package.json, and commits the file with it.
import { readFileSync, writeFileSync } from 'node:fs';

const { version } = JSON.parse(readFileSync(new URL('../package.json', import.meta.url), 'utf8'));
const file = new URL('../src/version.ts', import.meta.url);
const source = `/** The version of postext, written by scripts/version.mjs. */\nexport const POSTEXT_VERSION = '${version}';\n`;
let current = '';
try { current = readFileSync(file, 'utf8'); } catch { /* first run */ }
if (current !== source) writeFileSync(file, source);
