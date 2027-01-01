// Check the state leak in #2468. The 1.x APIs have no reset for TeX
// labels shared by drawings and MathML. Use two new processes per input.
// node rust/migration/public-formula-labels.mjs PACKAGE INPUT.ndjson OUTPUT.ndjson
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { openSync, closeSync, readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const [pkg, input, output] = process.argv.slice(2);
if (!input) throw new Error('Provide the 1.x package and the input and output files');
if (input === '--drawing' || input === '--markup') {
  const { tex, display = false, em = 16, lineBoxPx = 20, containerWidthPx = 480 } = JSON.parse(readFileSync(0, 'utf8'));
  const api = await import(pathToFileURL(resolve(pkg, 'dist/index.js')));
  await api.initMathEngine();
  if (input === '--drawing') {
    const drawing = api.renderMath(tex, display, em, { lineBoxPx, containerWidthPx });
    console.log(JSON.stringify({ drawing }));
  } else {
    const xml = api.texToMathML(tex, display);
    const word = await import(pathToFileURL(resolve(pkg, 'dist/word/index.js')));
    async function equation(options) {
      word.setTexToOmmlConverter(null);
      await word.initTexToOmml();
      return word.texToOmml(tex, display, options);
    }
    const omml = await equation({ size: 22 });
    const inherited = await equation();
    const styled = await equation({ font: 'Sample & A "X"', size: 28 });
    console.log(JSON.stringify({ xml, omml, inherited, styled }));
  }
} else {
  const file = openSync(output, 'wx');
  let checked = 0;
  for (const [index, row] of readFileSync(input, 'utf8').trimEnd().split('\n').entries()) {
    const { tex } = JSON.parse(row);
    if (!tex.includes('\\label{')) continue;
    function run(mode) {
      const result = spawnSync(process.execPath, [process.argv[1], pkg, mode], {
        input: row, encoding: 'utf8', maxBuffer: 8 * 1024 * 1024,
      });
      assert.equal(result.status, 0, result.stderr);
      return JSON.parse(result.stdout);
    }
    writeFileSync(file, JSON.stringify({ index, tex, ...run('--drawing'), ...run('--markup') }) + '\n');
    checked++;
  }
  closeSync(file);
  console.log(checked, 'independent 1.x conversions');
}
