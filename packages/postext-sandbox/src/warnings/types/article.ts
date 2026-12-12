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
