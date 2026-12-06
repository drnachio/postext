import type { BindingProfile, ListingRules, SpineStep } from '../../types/output/production.js';

// The binding profiles of print-on-demand platforms (#1774). Values from
// each platform's own help pages, read on 4 Dec 2026, unless a comment
// says otherwise. A platform changes them now and then: its template
// wins over these.

const IN = 25.4;

/** KDP's barcode box, 2 × 1.2 in, 0.25 in from the spine fold and the
 *  foot on a paperback (inkfluenceai.com, from the cover calculator's
 *  template). */
const KDP_PAPERBACK_BARCODE = { width: 2 * IN, height: 1.2 * IN, fromSpine: 0.25 * IN, fromFoot: 0.25 * IN };
/** On a case: 0.25 in from the 10 mm hinge, and 0.76 in from the foot of
 *  the cover file, of which 15 mm are the wrap ("Create a Hardcover
 *  Cover"). */
const KDP_HARDCOVER_BARCODE = { width: 2 * IN, height: 1.2 * IN, fromSpine: 10 + 0.25 * IN, fromFoot: 0.76 * IN - 15 };

/** KDP's listing (#1777): seven keyword boxes of 50 bytes each ("Make
 *  Your Book More Discoverable with Keywords"), a description of up to
 *  4,000 characters with a few HTML tags ("Description" in the title
 *  setup help). The keyword guide rules out claims of sales and the
 *  platform's programmes; words common to every listing ("book") and
 *  time-bound words ("new") are left to the author, as phrases like
 *  "picture book" or "gluten free" need them. */
export const KDP_LISTING: ListingRules = {
  platform: 'KDP',
  keywords: { max: 7, maxBytes: 50 },
  description: { maxChars: 4000, tags: ['b', 'br', 'em', 'h4', 'h5', 'h6', 'i', 'li', 'ol', 'p', 'strong', 'u', 'ul'] },
  bannedTerms: ['bestseller', 'best seller', 'best-seller', 'bestselling', 'best selling', 'best-selling', '#1', 'number one', 'on sale', 'available now', 'new release', 'kindle unlimited', 'kdp select', 'amazon'],
};

/** IngramSpark's listing (#1799), from Ingram's "Global Discoverability
 *  Guidance", read on 6 Dec 2026:
 *  https://marketing.ingramcontent.com/mrkng/documents/publishers/Global%20Discoverability%20Guide.pdf
 *  (the same text at
 *  https://www.ingramspark.com/blog/global-discoverability-guidance).
 *
 *  It asks for "at least seven keywords" as advice and sets no most, so
 *  no count is checked; its 250-byte short description has no field in
 *  the front matter. "Do not include active hyperlinks in your
 *  description" is checked for every platform. */
export const INGRAM_LISTING: ListingRules = {
  platform: 'IngramSpark',
  // "Separate keywords by semi-colons (500 character limit). Do not put
  // spaces in between keywords." (same guide, "Keywords")
  keywords: { maxLineChars: 500 },
  description: {
    // "Each book description field has a byte limit. […] 4000 bytes for
    // a full description" (same guide, "Book Descriptions")
    maxBytes: 4000,
    // "HTML can be used to format book descriptions but should be
    // limited to: <p>, <br />, <ul>, <ol>, <li>, <em> or <i>, <strong>
    // or <b>, and corresponding end tags." (same guide)
    tags: ['b', 'br', 'em', 'i', 'li', 'ol', 'p', 'strong', 'ul'],
  },
};

/** Lulu's listing (#1799), for a book in its retail distribution, from
 *  "Mandatory Print Book Distribution Requirements" (modified 24 Nov
 *  2026), read on 6 Dec 2026:
 *  https://help.lulu.com/en/support/solutions/articles/64000255462
 *
 *  The page sets no most for the description nor a number of keywords.
 *  "Your description cannot contain any advertisements or hyperlinks" is
 *  checked for every platform. */
export const LULU_LISTING: ListingRules = {
  platform: 'Lulu',
  // "Keywords must be less than 50 characters." (same page, "Keywords")
  keywords: { maxChars: 49 },
  description: {
    // "Your description must consist of at least 50 characters,
    // excluding blank spaces." (same page, "Description")
    minChars: 50,
    // "Do not use HTML tags or other text formatting for the
    // description." (same page, "Description")
    tags: [],
  },
};

// The built-in IngramSpark and Lulu profiles do not carry these rules: a
// cover built on one of them reports what it reported before the rules
// were here. A book that wants them checked sets `listing` on its own copy
// of the profile, or reads them with `listingRulesOf`.
//
// Neither platform publishes a barcode box as KDP does, a size at a place,
// so none of their profiles has a `barcodeBox` (read on 6 Dec 2026):
// - IngramSpark takes the publisher's barcode anywhere inside the back
//   cover's safe area, and when there is none asks for "an area of at
//   least 1.75" wide x 1" high" (File Creation Guide 8.24.26, "Cover:
//   Requirements"; https://www.ingramspark.com/hubfs/downloads/file-creation-guide.pdf)
//   and places its own "in the lower right corner of the back cover"
//   (https://help.ingramspark.com/hc/en-us/articles/35303841585933-Cover-Template-Generator).
//   No distance from the spine fold or the foot is given.
// - Lulu prints none on an uploaded cover: the book's own must stand on a
//   white ground "2.5" (63.5 mm) wide by 1.7" (43.18 mm) tall", "no closer
//   than 0.25" (6.35 mm) to any edge of the cover"
//   (https://help.lulu.com/en/support/solutions/articles/64000255462,
//   "Cover PDF"). A size and a clearance, not a place.

/** KDP paperback (kdp.amazon.com, "Create a Paperback Cover", "Print
 *  Options"): 0.125 in bleed and text inside the trim, 0.0625 in inside
 *  the spine folds, no allowance on the spine, spine lettering from 79
 *  pages. Trim 4–8.5 × 6–11.69 in. */
function kdpPaperback(id: string, paper: string, caliperIn: number, pages: { min: number; max: number }): BindingProfile {
  return {
    id,
    name: `KDP paperback, ${paper}`,
    printer: 'Amazon KDP',
    style: 'perfect',
    signature: 2,
    pageCaliper: caliperIn * IN,
    measures: { spineAllowance: 0, bleed: 0.125 * IN, hingeScore: 0, safeMargin: 0.125 * IN, spineSafe: 0.0625 * IN },
    accepts: { trim: { min: { width: 4 * IN, height: 6 * IN }, max: { width: 8.5 * IN, height: 11.69 * IN } }, pages },
    spineText: { minPages: 79, minSpine: 0 },
    barcodeBox: KDP_PAPERBACK_BARCODE,
    listing: KDP_LISTING,
  };
}

/** KDP case laminate. The help page gives no spine formula; KDP's cover
 *  calculator, measured by inkfluenceai.com (748 cases, 5 Nov 2026) and
 *  bookprinttools.com (29 Sep 2026), adds 4.8 mm to the pages, makes each
 *  board 5 mm wider and 6 mm taller than the trim and wraps 15 mm round it
 *  (0.591 in; the help page's "0.51 in" is a slip). Text 0.125 in inside
 *  the board edge, 10 mm hinge beside the spine kept clear. Here the 4.8 mm
 *  is the two 2 mm boards and 0.8 mm; trims 5.5 × 8.5 to 8.25 × 11 in,
 *  75–550 pages. */
function kdpHardcover(id: string, paper: string, caliperIn: number): BindingProfile {
  return {
    id,
    name: `KDP hardcover, ${paper}`,
    printer: 'Amazon KDP',
    style: 'caseFlat',
    signature: 2,
    pageCaliper: caliperIn * IN,
    measures: {
      spineAllowance: 0,
      board: 2,
      caseSpineAllowance: 0.8,
      square: 3,
      boardSetback: -2,
      joint: 0,
      turnIn: 15,
      // 0.125 in from the board edge, of which the board's 2 mm are kept
      // clear already.
      safeMargin: 0.125 * IN - 2,
      spineSafe: 0.0625 * IN,
      hingeClear: 10,
    },
    accepts: { trim: { min: { width: 5.5 * IN, height: 8.5 * IN }, max: { width: 8.25 * IN, height: 11 * IN } }, pages: { min: 75, max: 550 } },
    spineText: { minPages: 79, minSpine: 0 },
    barcodeBox: KDP_HARDCOVER_BARCODE,
    listing: KDP_LISTING,
  };
}

/** IngramSpark publishes no spine formula, only a template generator; the
 *  spine here is pages ÷ the paper's pages per inch from its Paper
 *  Specifications sheet (Rev. 8/18/23), marked as an estimate. File
 *  Creation Guide (8.24.26): 0.125 in bleed, 0.25 in safety recommended,
 *  spine safety 2 mm (1 mm under 0.35 in, the default here), no spine
 *  text under 48 pages, page counts even. */
function ingramPaperback(id: string, paper: string, ppi: number, maxPages: number): BindingProfile {
  return {
    id,
    name: `IngramSpark paperback, ${paper}`,
    printer: 'IngramSpark',
    style: 'perfect',
    signature: 2,
    pageCaliper: IN / ppi,
    spineEstimated: true,
    measures: { spineAllowance: 0, bleed: 0.125 * IN, hingeScore: 0, safeMargin: 0.25 * IN },
    accepts: { pages: { min: 18, max: maxPages } },
    spineText: { minPages: 48, minSpine: 0 },
  };
}

/** IngramSpark case laminate (File Creation Guide): board 0.185 in
 *  narrower and 0.25 in taller than the trim, 0.625 in wrap, a 0.5 in
 *  hinge either side of the spine, 0.125 in safety inside the folds. The
 *  spine steps in sixteenths on its template; the estimate here adds the
 *  boards to the paper's bulk. */
function ingramHardcover(id: string, paper: string, ppi: number): BindingProfile {
  return {
    id,
    name: `IngramSpark case laminate, ${paper}`,
    printer: 'IngramSpark',
    style: 'caseFlat',
    signature: 2,
    pageCaliper: IN / ppi,
    spineEstimated: true,
    measures: {
      spineAllowance: 0,
      board: 2,
      caseSpineAllowance: 0,
      square: 0.125 * IN,
      boardSetback: 0.185 * IN + 0.125 * IN,
      joint: 0.5 * IN,
      turnIn: 0.625 * IN,
      safeMargin: 0.125 * IN,
    },
    accepts: { pages: { min: 18, max: 840 } },
    spineText: { minPages: 48, minSpine: 0 },
  };
}

/** Lulu's casewrap spine by page count (help.api.lulu.com, "How is spine
 *  width calculated?"), inches. */
const LULU_CASEWRAP_SPINE: SpineStep[] = (
  [
    [84, 0.25], [140, 0.5], [168, 0.625], [194, 0.6875], [222, 0.75], [250, 0.8125], [278, 0.875], [306, 0.9375],
    [334, 1], [360, 1.0625], [388, 1.125], [416, 1.1875], [444, 1.25], [472, 1.3125], [500, 1.375], [528, 1.4375],
    [556, 1.5], [582, 1.5625], [610, 1.625], [638, 1.6875], [666, 1.75], [694, 1.8125], [722, 1.875], [750, 1.9375],
    [778, 2], [800, 2.0625],
  ] as const
).map(([upToPages, inches]) => ({ upToPages, mm: inches * IN }));

/** Lulu: paperback spine = pages ÷ 444 + 0.06 in, 0.125 in bleed, 0.5 in
 *  safety (upload page); casewrap 0.75 in wrap, 0.125 in overhang on head,
 *  foot and fore-edge, a hinge about 0.25 in from the spine, 0.125 in clear
 *  either side of spine text, the spine from Lulu's table. */
export const LULU_PROFILES: readonly BindingProfile[] = [
  {
    id: 'lulu-paperback',
    name: 'Lulu paperback',
    printer: 'Lulu',
    style: 'perfect',
    signature: 2,
    pageCaliper: IN / 444,
    measures: { spineAllowance: 0.06 * IN, bleed: 0.125 * IN, hingeScore: 0, safeMargin: 0.5 * IN, spineSafe: 0.125 * IN },
  },
  {
    id: 'lulu-casewrap',
    name: 'Lulu casewrap',
    printer: 'Lulu',
    style: 'caseFlat',
    signature: 2,
    spineTable: LULU_CASEWRAP_SPINE,
    measures: {
      board: 2,
      square: 0.125 * IN,
      boardSetback: 0,
      joint: 0,
      turnIn: 0.75 * IN,
      safeMargin: 0.125 * IN,
      spineSafe: 0.125 * IN,
      hingeClear: 0.25 * IN,
    },
    accepts: { pages: { min: 24, max: 800 } },
  },
];

export const KDP_PROFILES: readonly BindingProfile[] = [
  kdpPaperback('kdp-paperback-white', 'white paper', 0.002252, { min: 24, max: 828 }),
  kdpPaperback('kdp-paperback-cream', 'cream paper', 0.0025, { min: 24, max: 776 }),
  // Groundwood: 0.00235 in, from KDP's Paperback Submission Guidelines.
  kdpPaperback('kdp-paperback-groundwood', 'groundwood paper', 0.00235, { min: 24, max: 812 }),
  kdpPaperback('kdp-paperback-standard-color', 'standard color', 0.002252, { min: 72, max: 600 }),
  kdpPaperback('kdp-paperback-premium-color', 'premium color', 0.002347, { min: 24, max: 828 }),
  kdpHardcover('kdp-hardcover-white', 'white paper', 0.002252),
  kdpHardcover('kdp-hardcover-cream', 'cream paper', 0.0025),
  kdpHardcover('kdp-hardcover-premium-color', 'premium color', 0.002347),
];

export const INGRAM_PROFILES: readonly BindingProfile[] = [
  ingramPaperback('ingramspark-paperback-creme', 'creme 50 lb', 444, 1050),
  ingramPaperback('ingramspark-paperback-white', 'white 50 lb', 512, 1200),
  ingramPaperback('ingramspark-paperback-white-70', 'white 70 lb', 377, 900),
  ingramHardcover('ingramspark-hardcover-creme', 'creme 50 lb', 444),
  ingramHardcover('ingramspark-hardcover-white', 'white 50 lb', 512),
  ingramHardcover('ingramspark-hardcover-white-70', 'white 70 lb', 377),
];

/** Every print-on-demand profile, platform by platform. */
export const POD_BINDING_PROFILES: readonly BindingProfile[] = [...KDP_PROFILES, ...INGRAM_PROFILES, ...LULU_PROFILES];
