import { describe, expect, it } from 'vitest';
import {
  BUILT_IN_BINDING_PROFILES,
  GENERIC_BINDING_PROFILES,
  INGRAM_LISTING,
  KDP_LISTING,
  LULU_LISTING,
  POD_BINDING_PROFILES,
  isPrintOnDemandProfile,
  listingRulesOf,
  versionSheets,
  type BindingProfile,
  type ProductionVersion,
  type SpineSource,
  type VersionSheets,
} from '../../production/index.js';

// Where a version's spine comes from, and which profiles are a
// print-on-demand platform's (#1799).

const IN = 25.4;
const trim = { width: 6 * IN, height: 9 * IN };
const runs = [{ pages: 240, grammage: 90, bulk: 1.25 }];
const sheets = (binding: string | BindingProfile, extra: Partial<ProductionVersion> = {}) =>
  versionSheets({ id: 'v', name: 'V', binding, ...extra }, trim, runs) as VersionSheets;
const kinds = (s: VersionSheets) => s.warnings.map((w) => w.kind);

describe('where the spine comes from (#1799)', () => {
  const expected: Record<string, SpineSource> = {
    perfect: 'paper',
    'sewn-softcover': 'paper',
    'case-flat': 'paper',
    'case-round': 'paper',
    'kdp-paperback-white': 'pageCaliper',
    'kdp-paperback-cream': 'pageCaliper',
    'kdp-paperback-groundwood': 'pageCaliper',
    'kdp-paperback-standard-color': 'pageCaliper',
    'kdp-paperback-premium-color': 'pageCaliper',
    'kdp-hardcover-white': 'pageCaliper',
    'kdp-hardcover-cream': 'pageCaliper',
    'kdp-hardcover-premium-color': 'pageCaliper',
    'ingramspark-paperback-creme': 'estimate',
    'ingramspark-paperback-white': 'estimate',
    'ingramspark-paperback-white-70': 'estimate',
    'ingramspark-hardcover-creme': 'estimate',
    'ingramspark-hardcover-white': 'estimate',
    'ingramspark-hardcover-white-70': 'estimate',
    'lulu-paperback': 'pageCaliper',
    'lulu-casewrap': 'spineTable',
  };

  it('names the source of every built-in profile', () => {
    expect(BUILT_IN_BINDING_PROFILES.map((p) => p.id).sort()).toEqual(Object.keys(expected).sort());
    for (const profile of BUILT_IN_BINDING_PROFILES) {
      expect(sheets(profile.id).spine.source, profile.id).toBe(expected[profile.id]);
    }
    // The five sources all occur among them, with the override below.
    expect(new Set(Object.values(expected))).toEqual(new Set(['paper', 'pageCaliper', 'estimate', 'spineTable']));
  });

  it('is the override on any profile whose version sets the spine by hand', () => {
    for (const profile of BUILT_IN_BINDING_PROFILES) {
      const s = sheets(profile.id, { spineOverride: 17 });
      expect(s.spine.source, profile.id).toBe('override');
      expect(s.spine.used).toBe(17);
    }
  });

  it('agrees with the warnings, which follow from it', () => {
    for (const profile of BUILT_IN_BINDING_PROFILES) {
      for (const extra of [{}, { spineOverride: 17 }]) {
        const s = sheets(profile.id, extra);
        expect(kinds(s).includes('spineOverridden'), profile.id).toBe(s.spine.source === 'override');
        expect(kinds(s).includes('spineEstimated'), profile.id).toBe(s.spine.source === 'estimate');
      }
    }
  });

  it('gives the figure each source stands for', () => {
    const paper = sheets('perfect');
    expect(paper.spine.used).toBeCloseTo(paper.spine.block + paper.measures.spineAllowance, 9);
    expect(sheets('kdp-paperback-cream').spine.used).toBeCloseTo(240 * 0.0025 * IN, 9);
    expect(sheets('ingramspark-paperback-creme').spine.used).toBeCloseTo((240 / 444) * IN, 9);
    // Lulu's table: up to 250 pages, 0.8125 in.
    expect(sheets('lulu-casewrap').spine.used).toBeCloseTo(0.8125 * IN, 9);
    expect(sheets('lulu-casewrap').spine.caseSpine).toBeCloseTo(0.8125 * IN, 9);
  });

  it('reads a book\'s own profile by its fields, in the engine\'s order', () => {
    const own = (fields: Partial<BindingProfile>): BindingProfile => ({ id: 'own', name: 'Own', style: 'perfect', signature: 2, ...fields });
    const table = [{ upToPages: 400, mm: 20 }];
    expect(sheets(own({})).spine.source).toBe('paper');
    expect(sheets(own({ spineTable: table })).spine.source).toBe('spineTable');
    expect(sheets(own({ spineTable: [] })).spine.source).toBe('paper');
    expect(sheets(own({ pageCaliper: 0.06 })).spine.source).toBe('pageCaliper');
    // A thickness per page goes before a table, as the spine itself does.
    const both = sheets(own({ pageCaliper: 0.06, spineTable: table }));
    expect(both.spine.source).toBe('pageCaliper');
    expect(both.spine.used).toBeCloseTo(240 * 0.06 + both.measures.spineAllowance, 9);
    // An estimate whatever it is worked out from; the override over it.
    expect(sheets(own({ spineEstimated: true })).spine.source).toBe('estimate');
    expect(sheets(own({ spineEstimated: true, spineTable: table })).spine.source).toBe('estimate');
    expect(sheets(own({ spineEstimated: true }), { spineOverride: 12 }).spine.source).toBe('override');
  });
});

describe('isPrintOnDemandProfile (#1799)', () => {
  it('is true for every platform profile and false for the generic ones', () => {
    for (const p of POD_BINDING_PROFILES) expect(isPrintOnDemandProfile(p), p.id).toBe(true);
    for (const p of GENERIC_BINDING_PROFILES) expect(isPrintOnDemandProfile(p), p.id).toBe(false);
    expect(isPrintOnDemandProfile(undefined)).toBe(false);
  });

  it('knows a book\'s own copy of one under a new id and name', () => {
    for (const p of POD_BINDING_PROFILES) {
      const copy: BindingProfile = { ...p, id: `${p.id}-copy`, name: 'The house paperback' };
      delete copy.printer;
      expect(isPrintOnDemandProfile(copy), p.id).toBe(true);
    }
  });

  it('knows a copy by any one of the platform fields', () => {
    const own = (fields: Partial<BindingProfile>): BindingProfile => ({ id: 'own', name: 'Own', style: 'perfect', printer: 'A bindery', ...fields });
    expect(isPrintOnDemandProfile(own({}))).toBe(false);
    expect(isPrintOnDemandProfile(own({ accepts: { pages: { min: 24 } }, spineText: { minPages: 48 } }))).toBe(false);
    expect(isPrintOnDemandProfile(own({ spineTable: [] }))).toBe(false);
    expect(isPrintOnDemandProfile(own({ pageCaliper: 0.06 }))).toBe(true);
    expect(isPrintOnDemandProfile(own({ spineTable: [{ upToPages: 100, mm: 8 }] }))).toBe(true);
    expect(isPrintOnDemandProfile(own({ spineEstimated: true }))).toBe(true);
    expect(isPrintOnDemandProfile(own({ barcodeBox: { width: 50, height: 30, fromSpine: 6, fromFoot: 6 } }))).toBe(true);
    expect(isPrintOnDemandProfile(own({ listing: { platform: 'A store' } }))).toBe(true);
    // A profile that keeps a platform's id is one, whatever was taken off it.
    expect(isPrintOnDemandProfile({ id: 'lulu-casewrap', name: 'Stripped', style: 'caseFlat' })).toBe(true);
  });
});

describe('the listing rules of a profile\'s platform (#1799)', () => {
  const profile = (id: string) => BUILT_IN_BINDING_PROFILES.find((p) => p.id === id)!;

  it('gives a profile\'s own rules, else its platform\'s', () => {
    expect(listingRulesOf(profile('kdp-paperback-white'))).toBe(KDP_LISTING);
    expect(listingRulesOf(profile('ingramspark-hardcover-white'))).toBe(INGRAM_LISTING);
    expect(listingRulesOf(profile('lulu-paperback'))).toBe(LULU_LISTING);
    expect(listingRulesOf({ ...profile('lulu-casewrap'), id: 'house-casewrap' })).toBe(LULU_LISTING);
    const own = { platform: 'A store', keywords: { max: 3 } };
    expect(listingRulesOf({ ...profile('lulu-casewrap'), listing: own })).toBe(own);
    expect(listingRulesOf(profile('perfect'))).toBeUndefined();
    expect(listingRulesOf({ id: 'own', name: 'Own', style: 'perfect', printer: 'Lulu' })).toBeUndefined();
    expect(listingRulesOf(undefined)).toBeUndefined();
  });

  it('leaves the built-in IngramSpark and Lulu profiles without rules of their own', () => {
    for (const p of POD_BINDING_PROFILES) {
      expect(p.listing, p.id).toBe(p.printer === 'Amazon KDP' ? KDP_LISTING : undefined);
      expect(!!p.barcodeBox, p.id).toBe(p.printer === 'Amazon KDP');
    }
  });
});
