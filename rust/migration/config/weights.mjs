// Compare public CSS weight matching to a native family with the same cuts.
// CSS ordering is a host helper in 1.x. Neither kernel participates in it.
import { strict as assert } from 'node:assert';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
const require = createRequire(new URL('../../../packages/postext-cli/package.json', import.meta.url));
const p = await import(pathToFileURL(require.resolve('postext')).href);
assert.equal(p.activeEngineKind(), process.env.POSTEXT_ENGINE);
const sets = [
  [400], [400, 700], [700, 400], [400, 500, 700], [300, 500, 900],
  [200, 300, 600, 800], [375, 420, 465, 525], [350, 425, 480, 500, 501, 540, 550],
  [400, -600, -700], [-200, -900], [700, 600, 600, 400, -400, -550, -900],
  [1, 200, 399, 401, 499, 501, 600, 999, 1000],
];
// A negative weight means the italic variant. The first face wins an
// exact tie. Probe every integer CSS weight for both requested slants.
const queries = [1, 199, 300, 350, 399, 400, 401, 425, 449, 450, 480, 499, 500, 501,
  525, 550, 595, 600, 610, 700, 750, 900, 999, 1000];
const families = sets.map(cuts => {
  const pools = [false, true].map(italic => {
    const same = cuts.filter(w => (w < 0) === italic);
    const pool = same.length ? same : cuts;
    return pool.map(Math.abs);
  });
  return {cuts, pools};
});
const out = new Uint8Array(sets.length * 2000);
function choose() {
  let index = 0;
  for (const {cuts, pools} of families) {
    for (let style = 0; style < 2; ++style) {
      const pool = pools[style];
      for (let w = 1; w <= 1000; ++w) {
        const first = p.cssWeightOrder(w, pool)[0];
        let at = cuts.indexOf(style ? -first : first);
        if (at < 0) at = cuts.indexOf(style ? first : -first);
        if (at < 0) throw new Error('matched a face outside the family');
        out[index++] = at;
      }
    }
  }
  return index;
}
const ms = [];
for (let i = 0; i < 106; i++) {
  const start = performance.now();
  const end = choose();
  const elapsed = performance.now() - start;
  if (i >= 5) ms.push(elapsed);
  assert.equal(end, out.length);
}
console.log(JSON.stringify({sets, queries, indices: Array.from(out), ms}));
