// The BITS document type (#2005): the Book Interchange DTD's public
// identifier and system URL as NLM publishes them
// (https://jats.nlm.nih.gov/extensions/bits/). Both versions carry MathML 3.

import type { JatsDoctype } from '../doctype.js';
import type { JatsVersion } from '../types.js';
import type { BitsVersion } from './types.js';

const DATES: Record<BitsVersion, string> = { '2.2': '20250930', '2.1': '20220202' };

/** The JATS version each BITS version is built on. */
export const BITS_JATS: Record<BitsVersion, JatsVersion> = { '2.2': '1.4', '2.1': '1.3' };

/** The public and system identifiers of a BITS version's DTD. */
export function bitsDoctype(version: BitsVersion): JatsDoctype {
  const v = version.replace('.', '-');
  return {
    publicId: `-//NLM//DTD BITS Book Interchange DTD v${version} ${DATES[version]}//EN`,
    systemId: `https://jats.nlm.nih.gov/extensions/bits/${version}/BITS-book${v}.dtd`,
  };
}

/** `<!DOCTYPE book PUBLIC "…" "…">` */
export function bitsDoctypeDeclaration(version: BitsVersion): string {
  const d = bitsDoctype(version);
  return `<!DOCTYPE book PUBLIC "${d.publicId}" "${d.systemId}">`;
}
