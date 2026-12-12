// The document type of each JATS tag set and version, in its MathML 3
// form (the formulas are MathML 3): public identifiers and system URLs as
// NLM publishes them (https://jats.nlm.nih.gov).

import type { JatsTagSet, JatsVersion } from './types.js';

const DATES: Record<JatsVersion, string> = { '1.4': '20241031', '1.3': '20210610' };

const SETS: Record<JatsTagSet, { name: string; folder: string; file: string }> = {
  publishing: { name: 'Journal Publishing DTD', folder: 'publishing', file: 'JATS-journalpublishing' },
  archiving: { name: 'Journal Archiving and Interchange DTD', folder: 'archiving', file: 'JATS-archivearticle' },
  authoring: { name: 'Article Authoring DTD', folder: 'articleauthoring', file: 'JATS-articleauthoring' },
};

export interface JatsDoctype {
  publicId: string;
  systemId: string;
}

/** The public and system identifiers of a tag set's DTD. */
export function jatsDoctype(tagSet: JatsTagSet, version: JatsVersion): JatsDoctype {
  const s = SETS[tagSet];
  const v = version.replace('.', '-');
  return {
    publicId: `-//NLM//DTD JATS (Z39.96) ${s.name} with MathML3 v${version} ${DATES[version]}//EN`,
    systemId: `https://jats.nlm.nih.gov/${s.folder}/${version}/${s.file}${v}-mathml3.dtd`,
  };
}

/** `<!DOCTYPE article PUBLIC "…" "…">` */
export function doctypeDeclaration(tagSet: JatsTagSet, version: JatsVersion): string {
  const d = jatsDoctype(tagSet, version);
  return `<!DOCTYPE article PUBLIC "${d.publicId}" "${d.systemId}">`;
}
