import { describe, expect, it } from 'vitest';
import { versionSheets, barcodeBoxRect, listingReading, KDP_LISTING, type VersionSheets } from 'postext/production';
import { coverGuideShapes, familySwitches, getGuides, shownFamilies, DEFAULT_GUIDE_FAMILIES, GUIDE_FAMILIES } from './coverGuides.js';
import { coverIssueText } from './panel/coverLabels.js';
import { DEFAULT_LABELS } from '../types/defaultLabels.js';

// The bleed edge among the Cover panel's guides (#1799): there to switch
// on, and off until then, so the preview and the proof PNG show what they
// showed.

describe('the bleed guide in the Sandbox', () => {
  const IN = 25.4;
  const s = versionSheets({ id: 'v', name: 'V', binding: 'kdp-paperback-white' }, { width: 6 * IN, height: 9 * IN }, [{ pages: 200, grammage: 80, bulk: 1.6 }]) as VersionSheets;
  const built = { sheet: s.cover, barcodeBox: barcodeBoxRect(s.cover, s.profile.barcodeBox!)! };

  it('starts off, with the four families that were there on', () => {
    expect(getGuides().families).toEqual({ trim: true, folds: true, safe: true, barcode: true, bleed: false });
    expect(shownFamilies(getGuides().families)).toEqual([...DEFAULT_GUIDE_FAMILIES]);
    expect(coverGuideShapes(built, shownFamilies(getGuides().families))).toEqual(coverGuideShapes(built));
  });

  it('draws the sheet\'s edge once its switch is on', () => {
    const on = { ...getGuides().families, bleed: true };
    const shapes = coverGuideShapes(built, shownFamilies(on));
    expect(shapes[0]).toEqual({ family: 'bleed', kind: 'rect', rect: { x: 0, y: 0, width: s.cover.width, height: s.cover.height } });
    expect(shapes.slice(1)).toEqual(coverGuideShapes(built));
    // A switch off takes its family out, as before.
    expect(coverGuideShapes(built, shownFamilies({ ...on, safe: false })).some((g) => g.family === 'safe')).toBe(false);
  });

  it('reads a list of families as switches, and no list as the default set', () => {
    expect(familySwitches()).toEqual({ trim: true, folds: true, safe: true, barcode: true, bleed: false });
    expect(familySwitches(['trim', 'bleed'])).toEqual({ trim: true, folds: false, safe: false, barcode: false, bleed: true });
    expect(familySwitches(GUIDE_FAMILIES)).toEqual({ trim: true, folds: true, safe: true, barcode: true, bleed: true });
  });
});

describe('the checks of a listing counted in characters or bytes (#1799)', () => {
  it('have a line each, with their figures filled in', () => {
    const texts = [
      coverIssueText(DEFAULT_LABELS, { kind: 'listingKeywordTooManyChars', platform: 'Lulu', keyword: 'a long keyword', chars: 50, max: 49 }),
      coverIssueText(DEFAULT_LABELS, { kind: 'listingKeywordLineTooLong', platform: 'IngramSpark', chars: 509, max: 500 }),
      coverIssueText(DEFAULT_LABELS, { kind: 'listingDescriptionTooManyBytes', platform: 'IngramSpark', bytes: 4001, max: 4000 }),
      coverIssueText(DEFAULT_LABELS, { kind: 'listingDescriptionTooShort', platform: 'Lulu', chars: 49, min: 50 }),
    ];
    expect(texts[0]).toBe('“a long keyword” has 50 characters; Lulu takes 49.');
    expect(texts[1]).toContain('509 characters; IngramSpark takes 500');
    expect(texts[2]).toContain('4001 bytes');
    expect(texts[3]).toContain('at least 50');
    for (const t of texts) expect(t).not.toContain('__');
  });

  it('count a keyword as the engine\'s reading does', () => {
    const reading = listingReading({ keywords: ['novela histórica'] }, KDP_LISTING);
    expect(reading.keywords[0]).toMatchObject({ bytes: 17, chars: 16, maxBytes: 50 });
  });
});
