// The Books panel's "Export JATS…" (#1964) and "Export BITS…" (#2005):
// what the dialog asks, what the compile worker is handed for it, and the
// choices kept per book.

import { emailShaped } from 'postext';
import type { BitsSettings, BitsVersion, JatsFigureFormat, JatsMathMode, JatsProfile, JatsReferenceMode, JatsSettings, JatsTagSet, JatsVersion, JatsWarning, JatsWarningCode } from 'postext/jats';
import { getStorage, JATS_EXPORT_PREFIX } from '../../storage/persistence/storage.js';

/** What is downloaded: the XML (zipped with its figures when it has any),
 *  PubMed Central's package (with the book's PDF), a NISO MECA package,
 *  or the Crossref deposit of the article's DOI. */
export type JatsOutput = 'xml' | 'pmc' | 'meca' | 'crossref';

export const JATS_TAG_SETS = ['publishing', 'archiving', 'authoring'] as const satisfies readonly JatsTagSet[];
export const JATS_VERSIONS = ['1.4', '1.3'] as const satisfies readonly JatsVersion[];
export const JATS_PROFILES = ['none', 'pmc', 'scielo'] as const satisfies readonly JatsProfile[];
export const JATS_MATH = ['mathml+tex', 'mathml', 'tex'] as const satisfies readonly JatsMathMode[];
export const JATS_REFERENCES = ['both', 'element', 'mixed'] as const satisfies readonly JatsReferenceMode[];
export const JATS_FIGURES = ['original', 'png', 'tiff'] as const satisfies readonly JatsFigureFormat[];
export const JATS_OUTPUTS = ['xml', 'pmc', 'meca', 'crossref'] as const satisfies readonly JatsOutput[];
export const BITS_VERSIONS = ['2.2', '2.1'] as const satisfies readonly BitsVersion[];

export interface CrossrefFields {
  depositorName: string;
  depositorEmail: string;
  registrant: string;
  /** The article's landing page; its DOI's resolver URL when empty. */
  resourceUrl: string;
}

/** The dialog's choices. */
export interface JatsChoices {
  tagSet: JatsTagSet;
  version: JatsVersion;
  profile: JatsProfile;
  math: JatsMathMode;
  references: JatsReferenceMode;
  figures: JatsFigureFormat;
  output: JatsOutput;
  crossref: CrossrefFields;
  /** The BITS version of "Export BITS…", which shares the maths, the
   *  references and the figures with JATS. */
  bitsVersion: BitsVersion;
}

export const DEFAULT_JATS_CHOICES: JatsChoices = {
  tagSet: 'publishing',
  version: '1.4',
  profile: 'none',
  math: 'mathml+tex',
  references: 'both',
  figures: 'original',
  output: 'xml',
  crossref: { depositorName: '', depositorEmail: '', registrant: '', resourceUrl: '' },
  bitsVersion: '2.2',
};

/** What the compile worker writes. */
export interface JatsCompileOptions {
  settings: JatsSettings;
  output: JatsOutput;
  crossref?: { depositorName: string; depositorEmail: string; registrant: string; resourceUrl?: string };
}

/** What the compile worker writes for a BITS book: the XML, zipped with
 *  its figures when it has any. */
export interface BitsCompileOptions {
  settings: BitsSettings;
}

/** The BITS writer's options from the dialog's choices. */
export function bitsCompileOptions(c: JatsChoices): BitsCompileOptions {
  return { settings: { version: c.bitsVersion, math: c.math, references: c.references, figureFormat: c.figures } };
}

/** The worker's error when a Crossref deposit is asked of an article with
 *  no DOI: the dialog says it in the reader's words. */
export const JATS_NO_DOI = 'jats:no-doi';

/** The writer's options from the dialog's choices. A PMC package takes
 *  PNG figures unless TIFF is asked for (PMC refuses SVG). */
export function jatsCompileOptions(c: JatsChoices): JatsCompileOptions {
  const figureFormat: JatsFigureFormat = (c.output === 'pmc' || c.profile === 'pmc') && c.figures === 'original' ? 'png' : c.figures;
  const settings: JatsSettings = {
    tagSet: c.tagSet, version: c.version, profile: c.profile, math: c.math, references: c.references, figureFormat,
  };
  if (c.output !== 'crossref') return { settings, output: c.output };
  const url = c.crossref.resourceUrl.trim();
  return {
    settings,
    output: 'crossref',
    crossref: {
      depositorName: c.crossref.depositorName.trim(),
      depositorEmail: c.crossref.depositorEmail.trim(),
      registrant: c.crossref.registrant.trim(),
      ...(url ? { resourceUrl: url } : {}),
    },
  };
}


/** The Crossref fields that keep the deposit from being written: empty,
 *  or not an e-mail address / a web address. */
export function crossrefProblems(f: CrossrefFields): (keyof CrossrefFields)[] {
  const out: (keyof CrossrefFields)[] = [];
  if (!f.depositorName.trim()) out.push('depositorName');
  if (!emailShaped(f.depositorEmail.trim())) out.push('depositorEmail');
  if (!f.registrant.trim()) out.push('registrant');
  const url = f.resourceUrl.trim();
  if (url && !/^https?:\/\/\S+$/i.test(url)) out.push('resourceUrl');
  return out;
}

/** The groups the dialog lists the writer's and the checks' warnings in. */
export type JatsWarningGroup = 'metadata' | 'figures' | 'references' | 'math' | 'structure' | 'pmc' | 'scielo';

const GROUP_OF: Record<JatsWarningCode, JatsWarningGroup> = {
  noArticleMetadata: 'metadata', articleMetadata: 'metadata', missingIssn: 'metadata', missingAbstract: 'metadata', missingTitle: 'metadata',
  isbnInvalid: 'metadata', indexMarkUnplaced: 'structure',
  missingAltText: 'figures', resourceUnsupported: 'figures', figureMissing: 'figures', figureFormatKept: 'figures',
  referenceUnstructured: 'references', refUnresolved: 'references', citationsUnformatted: 'references',
  mathTexOnly: 'math', mathUnavailable: 'math',
  blockUnsupported: 'structure', xmlInvalid: 'structure',
  pmcRule: 'pmc', scieloRule: 'scielo',
};

const GROUP_ORDER: readonly JatsWarningGroup[] = ['structure', 'metadata', 'pmc', 'scielo', 'figures', 'references', 'math'];

/** The group a warning's code is listed in. */
export function jatsWarningGroup(code: JatsWarningCode): JatsWarningGroup {
  return GROUP_OF[code] ?? 'structure';
}

/** The warnings by group, in the order the dialog lists them. */
export function groupJatsWarnings(warnings: readonly JatsWarning[]): { group: JatsWarningGroup; warnings: JatsWarning[] }[] {
  const by = new Map<JatsWarningGroup, JatsWarning[]>();
  for (const w of warnings) {
    const g = jatsWarningGroup(w.code);
    by.set(g, [...(by.get(g) ?? []), w]);
  }
  return GROUP_ORDER.filter((g) => by.has(g)).map((group) => ({ group, warnings: by.get(group)! }));
}

const pick = <T extends string>(v: unknown, list: readonly T[], fallback: T): T => (list.includes(v as T) ? (v as T) : fallback);
const text = (v: unknown): string => (typeof v === 'string' ? v : '');

/** The choices last made for `projectId` (the defaults for a book never
 *  exported). */
export function loadJatsChoices(projectId: string): JatsChoices {
  let raw: Record<string, unknown> = {};
  try {
    const parsed: unknown = JSON.parse(getStorage()?.getItem(JATS_EXPORT_PREFIX + projectId) ?? '{}');
    if (parsed && typeof parsed === 'object') raw = parsed as Record<string, unknown>;
  } catch { /* unreadable: the defaults */ }
  const d = DEFAULT_JATS_CHOICES;
  const cr = (raw.crossref && typeof raw.crossref === 'object' ? raw.crossref : {}) as Record<string, unknown>;
  return {
    tagSet: pick(raw.tagSet, JATS_TAG_SETS, d.tagSet),
    version: pick(raw.version, JATS_VERSIONS, d.version),
    profile: pick(raw.profile, JATS_PROFILES, d.profile),
    math: pick(raw.math, JATS_MATH, d.math),
    references: pick(raw.references, JATS_REFERENCES, d.references),
    figures: pick(raw.figures, JATS_FIGURES, d.figures),
    output: pick(raw.output, JATS_OUTPUTS, d.output),
    crossref: {
      depositorName: text(cr.depositorName), depositorEmail: text(cr.depositorEmail),
      registrant: text(cr.registrant), resourceUrl: text(cr.resourceUrl),
    },
    bitsVersion: pick(raw.bitsVersion, BITS_VERSIONS, d.bitsVersion),
  };
}

export function saveJatsChoices(projectId: string, choices: JatsChoices): void {
  try {
    getStorage()?.setItem(JATS_EXPORT_PREFIX + projectId, JSON.stringify(choices));
  } catch { /* full or blocked: the choices last the visit */ }
}
