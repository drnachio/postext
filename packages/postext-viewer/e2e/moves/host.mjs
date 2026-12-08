// A host painter for some pages only (#1854): `host.html` with a host
// painter that takes one page. A key on another page paints by areas and
// moves, a move onto the host's page paints that page whole, and no move
// copies the host's painting; every page left to the viewer is the page
// painted whole, pixel for pixel, at several zooms and device pixel ratios.
import assert from 'node:assert/strict';

const BOOK = 'bundles/postext-guide.postext';
const CHAPTER = '4';

export async function hostChecks({ open, step }) {
  const page = await open(`moves/host.html?book=${BOOK}&chapter=${CHAPTER}&locale=en`);
  const told = (r) => r.pages.map((p) => `${p.index + 1}${p.byHost ? ' (host)' : ''}${p.named ? ' named' : ''}: ${p.sameCanvas ? (p.named ? 'by areas' : 'stands') : 'whole'}, ${p.hostCalls} host paints, ${p.pixels} px off, ${p.tint} px tinted`).join('; ');
  await step('a key on a page beside the host\'s paints by areas, the host\'s page stands', async () => {
    const r = await page.evaluate(() => window.e2e.beside());
    assert.ok(r, 'no edit leaves a page before it alone');
    console.log(`     Enter at ${r.place}, host takes page ${r.take + 1}: ${told(r)}`);
    const named = r.pages.filter((p) => p.named && !p.byHost);
    assert.ok(named.length > 0, 'no page named in view');
    for (const p of named) assert.ok(p.sameCanvas, `page ${p.index + 1} painted whole`);
    for (const p of r.pages) if (!p.byHost) {
      assert.equal(p.pixels, 0, `page ${p.index + 1}`);
      assert.equal(p.tint, 0, `page ${p.index + 1} copied the host's painting`);
    }
    assert.deepEqual(r.inView, [r.take, r.take + 1], 'the host\'s page and the next are not in view');
    const own = r.pages.find((p) => p.byHost);
    assert.equal(own.hostCalls, 0, 'the host\'s page was painted again');
    assert.ok(own.sameCanvas, 'the host\'s page was replaced');
  });
  await step('a move onto the host\'s page paints that page whole, by the host', async () => {
    const r = await page.evaluate(() => window.e2e.onto());
    console.log(`     Enter at ${r.place}, a move from page ${r.from + 1} onto page ${r.take + 1}, the host's: ${told(r)}`);
    assert.deepEqual(r.inView, [r.from, r.take], 'the pages the move joins are not in view');
    const own = r.pages.find((p) => p.byHost);
    assert.equal(own.hostCalls, 1);
    assert.ok(!own.sameCanvas, 'the host\'s page was made over by areas');
    const source = r.pages.find((p) => p.index === r.from);
    assert.ok(source?.sameCanvas, 'the page the move leaves was painted whole');
    for (const p of r.pages) if (!p.byHost) {
      assert.equal(p.pixels, 0, `page ${p.index + 1}`);
      assert.equal(p.tint, 0, `page ${p.index + 1} copied the host's painting`);
    }
  });
  await step('a move from the host\'s page is painted, not copied', async () => {
    const r = await page.evaluate(() => window.e2e.from());
    console.log(`     Enter at ${r.place}, a move from page ${r.take + 1}, the host's, onto page ${r.to + 1}: ${told(r)}`);
    assert.deepEqual(r.inView, [r.take, r.to], 'the pages the move joins are not in view');
    const own = r.pages.find((p) => p.byHost);
    assert.ok(own && !own.sameCanvas && own.hostCalls === 1, 'the host\'s page was not painted whole by the host');
    const target = r.pages.find((p) => p.index === r.to);
    assert.ok(target?.sameCanvas, 'the page the move lands on was painted whole');
    // A copy of the host's painting would put its tint here.
    for (const p of r.pages) if (!p.byHost) {
      assert.equal(p.pixels, 0, `page ${p.index + 1}`);
      assert.equal(p.tint, 0, `page ${p.index + 1} copied the host's painting`);
    }
  });
  await step('setDocument with a host painter for one page is as fast as with none', async () => {
    const t = await page.evaluate(() => window.e2e.timings());
    console.log(`     Enter at ${t.place} (pages ${t.named.map((n) => n + 1).join(', ')}), host takes page ${t.take + 1}: setDocument ${t.none.toFixed(2)} ms with no host painter, ${t.all.toFixed(2)} ms with one for every page, ${t.one.toFixed(2)} ms with one for that page`);
    // The pages left to the viewer are painted by areas: a page painted
    // whole on a canvas of its own and its areas copied (#1870), about
    // what a whole painting costs, with no page given a new bitmap.
    assert.ok(t.one <= t.none * 1.25 + 0.1, 'a host painter for one page is slower than none');
  });
  await page.close();
  // The viewer at other zooms and device pixel ratios (#1870): 0.25 at 2
  // is where a page painted by areas once differed from the whole
  // painting (a canvas scale of 0.5); 1.25 and 1.5 are ratios no whole
  // number of pixels to a CSS pixel.
  for (const [zoom, dpr] of [[0.25, 2], [0.3, 1.25], [0.5, 1.5], [0.75, 1]]) {
    const other = await open(`moves/host.html?book=${BOOK}&chapter=${CHAPTER}&locale=en&zoom=${zoom}`, { dpr });
    await step(`zoom ${zoom} at a device pixel ratio of ${dpr}: the pages painted by areas are the pages painted whole`, async () => {
      const r = await other.evaluate(() => window.e2e.beside());
      assert.ok(r, 'no edit leaves a page before it alone');
      console.log(`     Enter at ${r.place}, scale ${zoom * dpr}: ${told(r)}`);
      assert.ok(r.pages.some((p) => p.named && !p.byHost && p.sameCanvas), 'no page painted by areas');
      for (const p of r.pages) if (!p.byHost) assert.equal(p.pixels, 0, `page ${p.index + 1}`);
    });
    await other.close();
  }
}
