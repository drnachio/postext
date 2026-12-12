// postext/jats (#1964): journal articles as JATS XML (Publishing,
// Archiving or Authoring, 1.4 or 1.3), checked against PMC and SciELO
// rules, packed for PMC or as a NISO MECA package, and their Crossref
// deposit.

export { jatsDocument } from './document.js';
export { jatsChecks } from './checks/checks.js';
export { jatsDoctype, type JatsDoctype } from './doctype.js';
export { jatsPackage, type JatsPackageKind, type JatsPackageOptions } from './package/package.js';
export { crossrefDeposit, type CrossrefDepositOptions } from './crossref/deposit.js';
export { CREDIT_TERMS } from './front/contribs.js';
export type {
  JatsAsset, JatsChapterInput, JatsDocumentOptions, JatsFigureFormat, JatsMathMode, JatsProfile, JatsRaster,
  JatsReferenceMode, JatsResult, JatsSettings, JatsTagSet, JatsVersion, JatsWarning, JatsWarningCode,
} from './types.js';
