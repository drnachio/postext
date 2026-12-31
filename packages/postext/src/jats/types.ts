// The JATS writer's options, result and warnings (#1964).

import type { ArticleMetadata } from '../article/types.js';
import type { BundleStart } from '../bundle/types.js';
import type { CslItem } from '../citations/types.js';
import type { PostextConfig, Resource } from '../types.js';

/** Which JATS tag set the article is written in: Journal Publishing
 *  (blue), Archiving and Interchange (green) or Article Authoring
 *  (pumpkin). */
export type JatsTagSet = 'publishing' | 'archiving' | 'authoring';
export type JatsVersion = '1.4' | '1.3';
/** The rules of a repository on top of the DTD: PubMed Central or SciELO. */
export type JatsProfile = 'none' | 'pmc' | 'scielo';
/** How formulas are written: MathML and TeX side by side in
 *  `<alternatives>`, or one of them. */
export type JatsMathMode = 'mathml+tex' | 'tex' | 'mathml';
/** How each reference is written: structured (`element-citation`), as the
 *  citation style prints it (`mixed-citation`), or both. */
export type JatsReferenceMode = 'element' | 'mixed' | 'both';
/** The format figures are written in: PNG, TIFF, or the file as the book
 *  keeps it. */
export type JatsFigureFormat = 'png' | 'tiff' | 'original';

export interface JatsSettings {
  tagSet?: JatsTagSet;
  version?: JatsVersion;
  profile?: JatsProfile;
  math?: JatsMathMode;
  references?: JatsReferenceMode;
  figureFormat?: JatsFigureFormat;
  /** Folder the figures' `xlink:href` names (`''`, the default: beside
   *  the XML file). Written with a trailing `/` when it has none. */
  assetDir?: string;
}

/** A picture drawn to pixels, for a figure written as PNG or TIFF. */
export interface JatsRaster {
  width: number;
  height: number;
  /** Width × height × 4 bytes, RGBA. */
  rgba: Uint8Array;
}

export interface JatsChapterInput {
  id: string;
  markdown: string;
}

export interface JatsDocumentOptions {
  /** One article: usually one chapter. Several are the article's sections
   *  in order (the first chapter's front matter is the article's). */
  chapters: JatsChapterInput[];
  /** Numbering before the first chapter of this edition or excerpt. */
  start?: BundleStart;
  config: PostextConfig;
  resources?: Resource[];
  /** The bytes of a resource file (a picture's `fileId`). */
  resourceBytes?: (fileId: string) => Uint8Array | undefined;
  /** Draws a picture as pixels, for `figureFormat` png or tiff when the
   *  file is in another format (an SVG, a JPEG). Without it the file is
   *  kept as it is. */
  rasterize?: (bytes: Uint8Array, format: string, width?: number, height?: number) => Promise<JatsRaster | undefined>;
  jats?: JatsSettings;
  /** Language of the article (BCP 47); default the article's `lang`, else
   *  the document's. */
  lang?: string;
}

/** A file the XML names: a figure, written beside it. */
export interface JatsAsset {
  /** The path the XML names (`xlink:href`), `assetDir` included. */
  path: string;
  bytes: Uint8Array;
  /** MIME type. */
  mediaType: string;
  /** The resource it comes from. */
  resourceId: string;
}

export type JatsWarningCode =
  | 'missingAltText' | 'referenceUnstructured' | 'mathTexOnly' | 'mathUnavailable'
  | 'refUnresolved' | 'resourceUnsupported' | 'figureMissing' | 'figureFormatKept'
  | 'noArticleMetadata' | 'articleMetadata' | 'missingIssn' | 'missingAbstract' | 'missingTitle'
  | 'blockUnsupported' | 'citationsUnformatted'
  /** BITS (#2005): an ISBN with a wrong check digit or length; an index
   *  mark in text a BITS file cannot point to. */
  | 'isbnInvalid' | 'indexMarkUnplaced'
  | 'xmlInvalid' | 'pmcRule' | 'scieloRule';

/** A problem the writer or a check found. */
export interface JatsWarning {
  code: JatsWarningCode;
  message: string;
  /** Where: an element path (`article-meta/contrib[2]`), a resource id or
   *  a front matter path. */
  path?: string;
}

export interface JatsResult {
  xml: string;
  assets: JatsAsset[];
  warnings: JatsWarning[];
  /** The article's metadata, as read from the front matter. */
  article: ArticleMetadata;
  /** The works the reference list holds, in order. */
  references: CslItem[];
  /** The abstract's paragraphs as plain text (for a Crossref deposit). */
  abstract: string[];
  /** The settings the XML was written with, defaults filled in. */
  settings: Required<Omit<JatsSettings, 'assetDir'>> & { assetDir: string };
}
