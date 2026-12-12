// The article metadata warning (#1964), as the engine raises it from the
// `article` key of the front matter.

/** An identifier of the wrong shape or check digit, a role CRediT does not
 *  name, an undeclared affiliation id, a date that is not ISO: where
 *  (`path`), what is written (`value`) and the engine's English message. */
export type ArticleMetadataPayload = {
  kind: 'articleMetadata';
  code: 'orcid' | 'doi' | 'creditRole' | 'affiliationUndeclared' | 'date' | 'issn' | 'email' | 'ror' | 'shape';
  path: string;
  value?: string;
  message: string;
};

/** A warning of the JATS writer or of its checks (#2006), for the article
 *  the book is (the whole book as Export JATS… writes it): its code and
 *  English message as `postext/jats` gives them, the group the export
 *  dialog lists it in, and where (an element path, a resource id, a front
 *  matter path). */
export type JatsCheckPayload = {
  kind: 'jatsCheck';
  code: string;
  group: 'metadata' | 'figures' | 'references' | 'math' | 'structure' | 'pmc' | 'scielo';
  message: string;
  /** Empty when the warning names no place. */
  path: string;
};

/** The article warnings of the Checks panel (#1964, #2006). */
export type ArticleWarningPayload = ArticleMetadataPayload | JatsCheckPayload;
