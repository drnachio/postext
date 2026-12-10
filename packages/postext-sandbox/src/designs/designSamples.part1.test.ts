// The shipped designs on the guide (#1523, #1532): with their own parts, the
// guide paints no more solid pages than alone. The guide's running heads
// paint its blank versos in the part's colour, which only works with its
// own breaks (chapters on versos), so a design that replaces the headings
// leaves the guide its breaks. See designSamples.harness.ts.
import { beforeAll, describe, expect, it } from 'vitest';
import { applyDesign, initMathEngine, type Design } from 'postext';
import { guideBook, layOut, moreSolidPages, shippedDesigns, solidPages, stubCanvas, type SampleBook, type SolidCount } from './designSamples.harness.js';

stubCanvas();

describe('the shipped designs on the guide', () => {
  let guide: SampleBook;
  let alone: SolidCount;
  let designs: { id: string; design: Design }[];
  beforeAll(async () => {
    await initMathEngine();
    guide = await guideBook();
    designs = await shippedDesigns();
    alone = solidPages(layOut(guide, guide.config));
  }, 120_000);

  it('ships four designs, and the guide alone paints its cover and part dividers while keeping blank pages clean', () => {
    expect(designs.map((d) => d.id)).toEqual(['magazine', 'manual', 'novel', 'two-colour']);
    expect(alone.blank?.solid ?? 0).toBe(0);
    expect(alone.part?.solid).toBeGreaterThan(0);
  });

  it('ships the five composition conventions as designs of the composition part alone (#1540)', async () => {
    const conventions = (await shippedDesigns({ conventions: true })).filter((d) => d.id.startsWith('composition-'));
    expect(conventions.map((d) => d.id)).toEqual(['composition-de', 'composition-en-gb', 'composition-en-us', 'composition-es', 'composition-fr']);
    for (const { id, design } of conventions) expect(design.parts, id).toEqual(['composition']);
  });

  it('paints no solid page more under each shipped design', () => {
    for (const { id, design } of designs) {
      const config = applyDesign(guide.config, design);
      expect(moreSolidPages(alone, solidPages(layOut(guide, config))), id).toEqual([]);
    }
  }, 300_000);
});
