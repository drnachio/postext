// The BITS writer's options, result and book metadata (#2005).

import type { CslItem } from '../../citations/types.js';
import type { JatsAsset, JatsDocumentOptions, JatsFigureFormat, JatsMathMode, JatsReferenceMode, JatsWarning } from '../types.js';

/** BITS 2.2 (on JATS 1.4, the current release) or 2.1 (on JATS 1.3). */
export type BitsVersion = '2.2' | '2.1';

export interface BitsSettings {
  version?: BitsVersion;
  math?: JatsMathMode;
  references?: JatsReferenceMode;
  figureFormat?: JatsFigureFormat;
  /** Folder the figures' `xlink:href` names (`''`, the default: beside
   *  the XML file). */
  assetDir?: string;
}

export interface BitsDocumentOptions extends Omit<JatsDocumentOptions, 'jats'> {
  bits?: BitsSettings;
  /** The book's title when its front matter gives none (a bundle's
   *  name). */
  title?: string;
}

/** A contributor of the book: an author, an editor, a translator. */
export interface BitsContributor {
  type: 'author' | 'editor' | 'translator' | 'illustrator';
  /** The name as written. */
  name: string;
}

/** One of the book's ISBNs: of the whole book (front matter `isbn`,
 *  `eisbn`) or of a version it is manufactured in (`production.versions`). */
export interface BitsIsbn {
  value: string;
  /** `print` or `electronic`, when known. */
  format?: 'print' | 'electronic';
  /** The version's name (`Paperback`). */
  version?: string;
}

/** The book's metadata, as `book-meta` writes it. */
export interface BitsBookMeta {
  title?: string;
  subtitle?: string;
  contributors: BitsContributor[];
  isbns: BitsIsbn[];
  doi?: string;
  publisher?: string;
  publisherLocation?: string;
  /** ISO 8601: a year, a month or a day. */
  date?: string;
  edition?: string;
  copyright?: string;
  license?: string;
  abstract?: string;
  keywords: string[];
  /** The collection or work in several volumes it belongs to. */
  collection?: { title: string; isbn?: string };
  lang: string;
}

/** Where a piece of the book stands: before the chapters, among them, or
 *  after them. */
export type BitsMatter = 'front' | 'body' | 'back';

export interface BitsResult {
  xml: string;
  assets: JatsAsset[];
  warnings: JatsWarning[];
  book: BitsBookMeta;
  /** The works the reference list holds, in order. */
  references: CslItem[];
  /** The settings the XML was written with, defaults filled in. */
  settings: Required<Omit<BitsSettings, 'assetDir'>> & { assetDir: string };
}
