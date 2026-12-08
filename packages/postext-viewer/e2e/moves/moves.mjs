// Pages painted by moving their lines (#1848): `moves.html` on three
// chapters, at whole scales and at scales where a line is no whole number
// of pixels: the zoom steps of a viewer by device pixel ratios 1, 1.25,
// 1.5 and 2 (#1870), 0.7 (the scale of a page in the page editor's tests)
// and 1.73. Once the copies a fraction of a pixel off are painted again
// with the areas beside them, every page is the page painted whole, pixel
// for pixel, and so is the page with each area painted alone over it.
// `SCALES=0.5,2` runs those scales alone.
import assert from 'node:assert/strict';

const CHAPTERS = [
  { book: 'bundles/postext-guide.postext', chapter: '4', locale: 'en', name: 'the guide, "Setting the line"' },
  { book: 'bundles/postext-guide.postext', chapter: '10', locale: 'en', name: 'the guide, "Composed pages"' },
  { book: 'hongloumeng', chapter: 'chapters/en/028-chapter.md', locale: 'en', name: 'Hongloumeng, chapter 28' },
];

const SCALES = [2, 1.73, 1.5, 1.25, 1, 0.75, 0.7, 0.5, 0.375];

export async function movesChecks({ open, step }) {
  for (const { book, chapter, locale, name } of CHAPTERS) {
    const page = await open(`moves/moves.html?book=${book}&chapter=${encodeURIComponent(chapter)}&locale=${locale}`);
    for (const scale of process.env.SCALES ? process.env.SCALES.split(',').map(Number) : SCALES) {
      await step(`${name}, scale ${scale}: Enter and the join painted by moves are the pages painted whole`, async () => {
        const t = await page.evaluate((s) => window.e2e.run(s), scale);
        const ms = [...t.ms].sort((a, b) => a - b);
        console.log(`     ${t.laidOut} of ${2 * t.places} edits laid out ahead; ${t.pages} pages painted: ${t.moves} moves (${t.approximate} a fraction of a pixel off), ${t.areas} areas painted, ${t.wholePages} pages whole; a page ${ms.length ? ms[Math.floor(ms.length / 2)].toFixed(2) : '-'} ms at the median; ${t.before.pixels} pixels off by ${t.before.most} at most before those are painted again, ${t.after.pixels} after; ${t.alone.pixels} pixels off by ${t.alone.most} at most with each area painted alone`);
        assert.ok(t.laidOut > 0, 'no edit laid out ahead');
        assert.ok(t.moves > 0, 'no move');
        assert.equal(t.after.pixels, 0, t.fault);
        assert.equal(t.alone.pixels, 0, t.fault);
        assert.equal(t.unnamed, 0, t.fault);
      });
    }
    await page.close();
  }
}
