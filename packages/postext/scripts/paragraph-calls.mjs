// Setup for paragraph-calls.config.mjs. Vitest isolates each test file.
import { afterAll, expect } from 'vitest';
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { getMeasureDirection } from '../src/measure/rtl/bidiLines.js';
import { getMeasureLanguage } from '../src/measure/canvas/state.js';
import { getMeasureWritingMode } from '../src/measure/vertical.js';
import { getCjkLineBreak } from '../src/measure/cjk/cjkClasses.js';
import { getCjkComposition } from '../src/measure/cjk/cjkPunctuation/composition.js';
import { getMeasureScriptContext } from '../src/measure/script.js';

const dir = process.env.POSTEXT_PARAGRAPH_CALLS;
if (!dir) throw Error('Set POSTEXT_PARAGRAPH_CALLS to an empty directory');
const cases = new Set();
const file = expect.getState().testPath.replaceAll('\\', '/').split('/src/__tests__/').at(-1);
globalThis.captureParagraphCall = (op, args) => {
  const state = {
    language: getMeasureLanguage(),
    direction: getMeasureDirection(),
    writingMode: getMeasureWritingMode(),
    cjkLineBreak: getCjkLineBreak(),
    cjkComposition: getCjkComposition(),
    script: getMeasureScriptContext().enabled,
  };
  // Copy immediately. Some cases intentionally mutate their input.
  cases.add(JSON.stringify([expect.getState().currentTestName || 'setup', op, [...args], state]));
};
afterAll(() => {
  const path = join(dir, file.replaceAll('/', '-') + '.json');
  writeFileSync(path, '[' + [...cases].join(',\n') + ']', { flag: 'wx' });
});
