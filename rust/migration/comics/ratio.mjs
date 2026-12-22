// Check positive aspect ratios and binary64 extremes against the
// reference V8 host. Every row goes to the native assertion driver.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const [dir, file] = process.argv.slice(2);
const wasm = new WebAssembly.Module(readFileSync(file));
assert.deepEqual(WebAssembly.Module.imports(wasm), []);
const { score_log } = new WebAssembly.Instance(wasm).exports;
const rows = kind => readFileSync(dir + "/wasm/ranking-" + kind + ".jsonl", "utf8").trim()
  .split("\n").map(line => JSON.parse(line));
const inputs = rows("inputs");
let count = 0;
function run(x) {
  assert.ok(Number.isFinite(x) && x > 0);
  const expected = Math.log(x);
  assert.equal(score_log(x), expected, String(x));
  console.log(x, expected);
  count++;
}

for (const [j, result] of rows("results").entries()) {
  const { key, trials } = inputs[j];
  assert.equal(key, result.key);
  for (const [i, trial] of result.control.entries()) {
    for (const choice of trial) run(choice.aspect / trials[i][0]);
  }
}
assert.equal(count, 5837);

let seed = 12;
for (let i = 0; i < 120000; i++) {
  seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
  const x = seed / 2 ** 32;
  run(x * 6);
  if (i < 40000) {
    run((1 + x) * 2 ** (i % 2098 - 1074));
    run(1 + (2 * x - 1) / 2 ** 20);
  }
}
assert.equal(count, 205837);
