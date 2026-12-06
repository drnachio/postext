import { INGRAM_LISTING, LULU_LISTING, POD_BINDING_PROFILES } from '../defaults/output/podProfiles.js';
import { BUILT_IN_BINDING_PROFILES, DEFAULT_SPINE_TEXT } from '../defaults/output/production.js';
import type { BindingProfile, BindingStyle, ListingRules, ProductionVersion, TrimMm } from '../types/output/production.js';
import {
  caseSheet,
  caseSpineWidth,
  endpaperSheet,
  jacketSheet,
  mirrorSheet,
  softcoverSheet,
  type ProductionSheet,
} from './geometry.js';
import { parseIsbn, type IsbnError } from './isbn.js';
import { checkProfileAccepts, resolveBindingMeasures, type ProfileOutOfRangeWarning, type ResolvedBindingMeasures } from './measures.js';
import { spineFromCaliper, spineFromRuns, spineFromTable, type PageRun, type SpineReading, type SpineSource } from './spine.js';

/** Whether a style is bound in a case: a jacket instead of flaps, and
 *  endpapers. */
export const isCaseBinding = (style: BindingStyle): boolean => style === 'caseFlat' || style === 'caseRound';

export type ProductionWarning =
  | ProfileOutOfRangeWarning
  | { kind: 'bindingProfileMissing'; profile: string }
  | { kind: 'isbnInvalid'; isbn: string; error: IsbnError }
  | { kind: 'spineOverridden'; calculated: number; used: number }
  | { kind: 'signatureBlanks'; blanks: number }
  | { kind: 'spineTooThinForText'; spine: number; minSpine: number }
  | { kind: 'spineTextTooFewPages'; pages: number; minPages: number }
  | { kind: 'pagesOutOfRange'; profile: string; pages: number; limit: number; side: 'min' | 'max' }
  | { kind: 'spineEstimated'; profile: string; spine: number };

/** The spine of a version's book by its profile (a platform's thickness
 *  per page, a step table, or the book's own paper), the spine its sheets
 *  use, and where that one comes from: the version's own figure before
 *  any other, and a profile's figure as an estimate when the profile says
 *  it is one. The spine is worked out here and nowhere else: the
 *  `spineOverridden` and `spineEstimated` warnings follow from `source`. */
function readSpine(
  profile: BindingProfile,
  runs: readonly PageRun[],
  allowance: number,
  override: number | undefined,
): { reading: SpineReading; used: number; source: SpineSource } {
  const count = runs.reduce((n, r) => n + r.pages, 0);
  let reading: SpineReading;
  let source: SpineSource;
  if (profile.pageCaliper !== undefined) {
    reading = spineFromCaliper(count, profile.signature, profile.pageCaliper, allowance);
    source = 'pageCaliper';
  } else {
    reading = spineFromRuns(runs, profile.signature, allowance);
    source = 'paper';
    if (profile.spineTable?.length) {
      reading = { ...reading, spine: spineFromTable(profile.spineTable, reading.pages) };
      source = 'spineTable';
    }
  }
  if (override !== undefined) return { reading, used: override, source: 'override' };
  return { reading, used: reading.spine, source: profile.spineEstimated ? 'estimate' : source };
}

/** The fields only a print-on-demand platform's profile carries: its
 *  thickness per page, its table of spines, the mark of an estimated
 *  spine, its barcode box and its listing rules. */
const carriesPlatformRules = (p: BindingProfile): boolean =>
  p.pageCaliper !== undefined || !!p.spineTable?.length || p.spineEstimated === true || p.barcodeBox !== undefined || p.listing !== undefined;

/**
 * Whether a binding profile is a print-on-demand platform's: one of
 * `POD_BINDING_PROFILES`, or a book's own copy of one under a new id and
 * name.
 *
 * A copy is known by what it carries, not by its id: any of `pageCaliper`,
 * a `spineTable` with steps, `spineEstimated`, `barcodeBox` or `listing`.
 * Every built-in platform profile has `pageCaliper` or a `spineTable`, and
 * none of the generic ones (`GENERIC_BINDING_PROFILES`) has any of the
 * five, so a copy stays recognised while it keeps its spine rule. `printer`
 * is not read: a bindery's own profile names its printer too. A profile
 * that keeps a built-in platform id is one whatever its fields.
 */
export function isPrintOnDemandProfile(profile: BindingProfile | undefined): boolean {
  if (!profile) return false;
  return carriesPlatformRules(profile) || POD_BINDING_PROFILES.some((p) => p.id === profile.id);
}

/**
 * The rules a profile's platform publishes for a book's listing: the
 * profile's own `listing`, else `INGRAM_LISTING` for an IngramSpark
 * profile and `LULU_LISTING` for a Lulu one, by its `printer` (a copy
 * keeps it). The built-in profiles of those two platforms carry no
 * `listing`, so `buildCover` reports nothing about their listing: a host
 * that wants it read asks here, and passes the rules to `listingReading`
 * or `lintListing`.
 */
export function listingRulesOf(profile: BindingProfile | undefined): ListingRules | undefined {
  if (!profile) return undefined;
  if (profile.listing) return profile.listing;
  if (!isPrintOnDemandProfile(profile)) return undefined;
  return profile.printer === 'IngramSpark' ? INGRAM_LISTING : profile.printer === 'Lulu' ? LULU_LISTING : undefined;
}

/** Everything that is manufactured for one version of a book. */
export interface VersionSheets {
  version: string;
  profile: BindingProfile;
  measures: ResolvedBindingMeasures;
  spine: SpineReading & {
    /** The spine the sheets use, mm: the calculated one, or the
     *  version's `spineOverride`. For a case, the block's (the case's own
     *  is `caseSpine`). */
    used: number;
    /** Where `used` comes from: a figure set by hand, an estimate, the
     *  printer's thickness per page, the printer's table, or the book's
     *  paper. */
    source: SpineSource;
    caseSpine?: number;
  };
  /** The softcover's cover, or the case's covering. */
  cover: ProductionSheet;
  jacket?: ProductionSheet;
  endpapers?: { front: ProductionSheet; back: ProductionSheet };
  /** The version's ISBN as the barcode's thirteen digits. */
  isbn13?: string;
  warnings: ProductionWarning[];
}

/** The binding profile a version names: its own, one of the library's, or
 *  a built-in one. */
export function findBindingProfile(
  ref: ProductionVersion['binding'],
  library: readonly BindingProfile[] = [],
): BindingProfile | undefined {
  if (typeof ref !== 'string') return ref;
  return library.find((p) => p.id === ref) ?? BUILT_IN_BINDING_PROFILES.find((p) => p.id === ref);
}

/**
 * The sheets of one version of a book: from the trim, the runs of paper of
 * its laid-out pages (see `pageRunsOf`) and its binding, the spine, the
 * cover (or case), the jacket, the endpapers, and what to warn about.
 * Returns undefined when the version's binding profile cannot be found.
 */
export function versionSheets(
  version: ProductionVersion,
  trim: TrimMm,
  runs: readonly PageRun[],
  options: { library?: readonly BindingProfile[]; rtl?: boolean } = {},
): VersionSheets | { warnings: ProductionWarning[] } {
  const profile = findBindingProfile(version.binding, options.library);
  if (!profile) {
    return { warnings: [{ kind: 'bindingProfileMissing', profile: String(version.binding) }] };
  }
  const warnings: ProductionWarning[] = [];
  const m = resolveBindingMeasures(profile, trim, version.overrides);
  const { reading, used, source } = readSpine(profile, runs, m.spineAllowance, version.spineOverride);
  if (source === 'override') warnings.push({ kind: 'spineOverridden', calculated: reading.spine, used });
  else if (source === 'estimate') warnings.push({ kind: 'spineEstimated', profile: profile.id, spine: reading.spine });
  if (reading.blanks > 0) warnings.push({ kind: 'signatureBlanks', blanks: reading.blanks });
  warnings.push(...checkProfileAccepts(profile, trim, used));
  const pages = profile.accepts?.pages;
  if (pages?.min !== undefined && reading.pages < pages.min) warnings.push({ kind: 'pagesOutOfRange', profile: profile.id, pages: reading.pages, limit: pages.min, side: 'min' });
  if (pages?.max !== undefined && reading.pages > pages.max) warnings.push({ kind: 'pagesOutOfRange', profile: profile.id, pages: reading.pages, limit: pages.max, side: 'max' });
  // A step table gives the case's finished spine: no boards are added.
  const tabled = !!profile.spineTable?.length && version.spineOverride === undefined;
  const caseSpineOf = (spine: number) => (tabled ? spine : caseSpineWidth(spine, profile.style, m));
  // The spine that is lettered: the cover's on a softcover, the case's
  // (boards and allowances added to the pages) on a hardcover.
  const lettered = isCaseBinding(profile.style) ? caseSpineOf(used) : used;
  const minSpine = version.spineText?.minSpine ?? profile.spineText?.minSpine ?? DEFAULT_SPINE_TEXT.minSpine;
  const minPages = version.spineText?.minPages ?? profile.spineText?.minPages;
  if (lettered < minSpine) warnings.push({ kind: 'spineTooThinForText', spine: lettered, minSpine });
  else if (minPages !== undefined && reading.pages < minPages) warnings.push({ kind: 'spineTextTooFewPages', pages: reading.pages, minPages });

  let isbn13: string | undefined;
  if (version.isbn) {
    const r = parseIsbn(version.isbn);
    if (r.ok) isbn13 = r.isbn13;
    else warnings.push({ kind: 'isbnInvalid', isbn: version.isbn, error: r.error });
  }

  const base = { version: version.id, profile, measures: m, warnings, ...(isbn13 ? { isbn13 } : {}) };
  // A book bound on the right has its front cover on the left of the sheet.
  const side = (sheet: ProductionSheet) => (options.rtl ? mirrorSheet(sheet) : sheet);
  if (!isCaseBinding(profile.style)) {
    return { ...base, spine: { ...reading, used, source }, cover: side(softcoverSheet(trim, used, m, !!version.flaps)) };
  }
  const caseSpine = caseSpineOf(used);
  return {
    ...base,
    spine: { ...reading, used, source, caseSpine },
    cover: side(caseSheet(trim, caseSpine, m)),
    ...(version.flaps ? { jacket: side(jacketSheet(trim, caseSpine, m)) } : {}),
    endpapers: {
      front: endpaperSheet(trim, m, 'front', options.rtl),
      back: endpaperSheet(trim, m, 'back', options.rtl),
    },
  };
}
