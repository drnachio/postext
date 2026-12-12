// Article metadata (#1964): the `article` key of a chapter's front matter,
// structured data about a journal article (authors, affiliations, funding,
// licence, dates, DOI) read by the title block placeholders, the PDF XMP,
// the EPUB package, the HTML `citation_*` meta tags and the JATS writer.

/** The 14 CRediT contributor roles (https://credit.niso.org), as kebab-case ids. */
export const CREDIT_ROLES = [
  'conceptualization', 'data-curation', 'formal-analysis', 'funding-acquisition',
  'investigation', 'methodology', 'project-administration', 'resources', 'software',
  'supervision', 'validation', 'visualization', 'writing-original-draft',
  'writing-review-editing',
] as const;
export type CreditRole = (typeof CREDIT_ROLES)[number];

export interface ArticlePersonName {
  given?: string;
  family: string;
  /** e.g. "Jr." */
  suffix?: string;
}

export interface ArticleAuthor {
  /** Written `name: Ana Ruiz` (split on the last space) or `{ given, family }`. */
  name: ArticlePersonName;
  /** 16 digits with hyphens, checksum checked (ISO 7064 11,2); a URL form is accepted. */
  orcid?: string;
  /** Ids of `affiliations` entries. */
  affiliations: string[];
  corresponding?: boolean;
  email?: string;
  /** CRediT roles. */
  roles: CreditRole[];
  /** A collaboration or group author instead of a person (`collab: …`). */
  collab?: string;
  /** Equal contribution with others flagged the same. */
  equalContrib?: boolean;
}

export interface ArticleAffiliation {
  id: string;
  institution?: string;
  department?: string;
  city?: string;
  /** ISO 3166-1 alpha-2 code (`ES`) or a country name. */
  country?: string;
  /** ROR id URL, e.g. https://ror.org/02gfys938 */
  ror?: string;
  /** The whole affiliation as one line, when not split into parts. */
  text?: string;
}

export interface ArticleFunding {
  funder: string;
  /** Funder Registry DOI or ROR. */
  funderId?: string;
  award?: string;
  /** Ids (or 1-based indices) of the authors the award went to. */
  recipients?: string[];
}

export interface ArticleJournal {
  title: string;
  abbrev?: string;
  issn?: { print?: string; electronic?: string };
  publisher?: string;
  /** Journal id for PMC/NLM (`nlm-ta`), publisher id, etc. */
  ids?: Record<string, string>;
}

export interface ArticleLicense {
  /** SPDX-like id: CC-BY-4.0, CC-BY-NC-4.0, CC0-1.0 … */
  type?: string;
  url?: string;
  statement?: string;
}

export interface ArticleDates {
  received?: string;
  revised?: string;
  accepted?: string;
  published?: string;
  /** Online-first / epub date. */
  epub?: string;
}

export interface ArticleMetadata {
  /** JATS `@article-type`: research-article, review-article, case-report, editorial, letter… */
  type: string;
  title?: string;
  subtitle?: string;
  /** Short running title. */
  shortTitle?: string;
  journal?: ArticleJournal;
  volume?: string;
  issue?: string;
  fpage?: string;
  lpage?: string;
  /** Electronic location id (article number) when there are no page numbers. */
  elocation?: string;
  doi?: string;
  /** Publisher's own article id. */
  publisherId?: string;
  dates: ArticleDates;
  license?: ArticleLicense;
  copyright?: { holder?: string; year?: string; statement?: string };
  keywords: string[];
  /** Plain-text abstract from the front matter (a `:::abstract` block in the text wins). */
  abstract?: string;
  funding: ArticleFunding[];
  authors: ArticleAuthor[];
  affiliations: ArticleAffiliation[];
  /** Subject headings (`subj-group`). */
  subjects: string[];
  /** Language of the article (BCP 47), defaults to the document's. */
  lang?: string;
  /** Translated titles and abstracts: `{ es: { title, abstract } }`. */
  translations: Record<string, { title?: string; abstract?: string; keywords?: string[] }>;
}

export type ArticleIssueCode =
  | 'orcid' | 'doi' | 'creditRole' | 'affiliationUndeclared' | 'date' | 'issn'
  | 'email' | 'ror' | 'shape';

/** A problem found reading `article`; surfaced as the `articleMetadata` warning. */
export interface ArticleIssue {
  code: ArticleIssueCode;
  /** Dotted path in the front matter, e.g. `article.authors.1.orcid`. */
  path: string;
  value?: string;
  message: string;
}
