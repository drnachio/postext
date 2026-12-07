// Pages painted by moving their lines (#1848): `moves.html` on three
// chapters, at a whole scale and at two where a line is no whole number of
// pixels (0.7, the scale of a page in the page editor's tests). Once the
// copies a fraction of a pixel off are painted again with the areas beside
// them, every page is the page painted whole, pixel for pixel.
import assert from 'node:assert/strict';

const CHAPTERS = [
  { book: 'bundles/postext-guide.postext', chapter: '4', locale: 'en', name: 'the guide, "Setting the line"' },
  { book: 'bundles/postext-guide.postext', chapter: '10', locale: 'en', name: 'the guide, "Composed pages"' },
  { book: 'hongloumeng', chapter: 'chapters/en/028-chapter.md', locale: 'en', name: 'Hongloumeng, chapter 28' },
];

export async function movesChecks({ open, step }) {
  for (const { book, chapter, locale, name } of CHAPTERS) {
    const page = await open(`moves/moves.html?book=${book}&chapter=${encodeURIComponent(chapter)}&locale=${locale}`);
    for (const scale of [2, 1.73, 0.7]) {
      await step(`${name}, scale ${scale}: Enter and the join painted by moves are the pages painted whole`, async () => {
        const t = await page.evaluate((s) => window.e2e.run(s), scale);
        const ms = [...t.ms].sort((a, b) => a - b);
        console.log(`     ${t.laidOut} of ${2 * t.places} edits laid out ahead; ${t.pages} pages painted: ${t.moves} moves (${t.approximate} a fraction of a pixel off), ${t.areas} areas painted, ${t.wholePages} pages whole; a page ${ms.length ? ms[Math.floor(ms.length / 2)].toFixed(2) : '-'} ms at the median; ${t.before.pixels} pixels off by ${t.before.most} at most before those are painted again, ${t.after.pixels} after`);
        assert.ok(t.laidOut > 0, 'no edit laid out ahead');
        assert.ok(t.moves > 0, 'no move');
        assert.equal(t.after.pixels, 0, t.fault);
        assert.equal(t.unnamed, 0, t.fault);
      });
    }
    await page.close();
  }
}
