// postext/jats (#1964): journal articles as JATS XML (Publishing,
// Archiving or Authoring, 1.4 or 1.3), checked against PMC and SciELO
// rules, packed for PMC or as a NISO MECA package, and their Crossref
// deposit; books as BITS XML (#2005), the JATS sibling for books.

export { jatsDocument } from './document.js';
export { jatsChecks } from './checks/checks.js';
/** The checks' XML reader, for a page that shows a JATS or BITS file
 *  (the Sandbox's JATS tab, #2006): elements, attributes and text. */
export { parseXml, pathOf, type XmlElement, type XmlNode } from './checks/dom.js';
export { jatsDoctype, type JatsDoctype } from './doctype.js';
export { jatsPackage, type JatsPackageKind, type JatsPackageOptions } from './package/package.js';
export { crossrefDeposit, type CrossrefDepositOptions, type CrossrefDepositArticle, type CrossrefIssueDepositOptions } from './crossref/deposit.js';
export { CREDIT_TERMS } from './front/contribs.js';
export type {
  JatsAsset, JatsChapterInput, JatsDocumentOptions, JatsFigureFormat, JatsMathMode, JatsProfile, JatsRaster,
  JatsReferenceMode, JatsResult, JatsSettings, JatsTagSet, JatsVersion, JatsWarning, JatsWarningCode,
} from './types.js';
export { bitsDocument } from './bits/document.js';
export { bitsChecks } from './bits/checks.js';
export { bitsDoctype } from './bits/doctype.js';
export type { BitsBookMeta, BitsContributor, BitsDocumentOptions, BitsIsbn, BitsResult, BitsSettings, BitsVersion } from './bits/types.js';
