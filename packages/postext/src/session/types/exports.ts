// Options of an export and the files that go with it.

import type { EpubDeliveryEstimate } from '../../defaults/output/epubGeneration.js';
import type { PreflightIssue } from '../../checks/preflight.js';

/** Check office margins only, a press job using RGB, or CMYK production. */
export type PrintCheckScope = 'office' | 'press' | 'cmyk';

/** Preflight in book coordinates. Subtract pageIndexOffset from a
 *  finding's pageIndex to look up its printed number. */
export interface PrintChecks {
  issues: PreflightIssue[];
  pageIndexOffset: number;
  pageNumbers: number[];
}

/** One entry in a SCORM organization. A group has children. A leaf
 *  refers to a zero-based chapter and optionally a section within it. */
export interface ScormItem {
  title: string;
  doc?: number;
  /** Half-open UTF-16 offsets in the original Markdown, including
   *  front matter. Omit end to take the rest of the chapter. */
  range?: { start: number; end?: number };
  children?: ScormItem[];
}

export interface ExportOptions {
  /** Place fixed HTML pages side by side when there is room. */
  html?: { sideBySide?: boolean };
  /** Check capabilities().courseOptions when supplying your own module. */
  scorm?: {
    version?: '1.2' | '2004';
    layout?: 'reflowable' | 'fixed';
    /** Defaults to one unit per chapter. An empty selection is an error. */
    items?: readonly ScormItem[];
    passingScore?: number;
    coverFile?: string;
  };
  /** Overrides for EPUB generation. Check capabilities().epubReport first. */
  epub?: {
    /** Name of a cover image inside the opened project. */
    coverFile?: string;
    /** Alternatively provide an image with this export, even after layout. */
    cover?: Uint8Array;
    /** A fixed EPUB already shows this image as its first page. */
    coverShowsFirstPage?: boolean;
    /** Request panel navigation in a fixed-layout comic. */
    kindlePanelView?: boolean;
  };
  /** IDML requires composed pages. Request standalone font companions with embedFonts. */
  idml?: {
    images?: 'embed' | 'link';
    lineBreaks?: 'keep' | 'reflow';
    text?: 'thread' | 'frames';
    spreads?: 'auto' | 'single' | 'facing';
    originals?: boolean;
    forms?: boolean;
    inlineObjects?: boolean;
    styleNames?: Record<string, string>;
  };
  /** Applies to all three Word designs. Only docx-facsimile requires composition. */
  word?: {
    /** Include the original Markdown and review map. Defaults to true. */
    includeSource?: boolean;
    /** Associate a review with an external record. Defaults to a deterministic ID. */
    exportId?: string;
  };
  /** Optional in-process PDF support is listed by capabilities(). */
  pdf?: {
    conformance?: string[];
    accessible?: boolean;
    viewerActions?: boolean;
    outlines?: boolean;
    pageNegative?: boolean;
    colorSpace?: 'rgb' | 'cmyk' | 'grayscale';
    /** File in the opened project, never a path on the host. */
    profileFile?: string;
    /** Original sources when the print inputs are derived. Only the kinds
     *  requested by the project's archive settings may be attached. */
    archiveSources?: {
      markdown?: readonly { name: string; text: string }[];
      config?: unknown;
      resources?: readonly unknown[];
    };
  };
  metadata?: {
    title?: string;
    subtitle?: string;
    language?: string;
    identifier?: string;
    date?: string;
    modified?: string;
    publisher?: string;
    rights?: string;
    description?: string;
    creators?: string[];
    subjects?: string[];
  };
  /** JATS and BITS interchange options. A package returns binary ZIP data. */
  scholarly?: {
    version?: '1.3' | '1.4' | '2.1' | '2.2';
    tagSet?: 'publishing' | 'archiving' | 'authoring';
    profile?: 'none' | 'pmc' | 'scielo';
    math?: 'mathml+tex' | 'mathml' | 'tex';
    references?: 'both' | 'element' | 'mixed';
    /** Use the edition's CSL settings or first-citation numbering (wire default). */
    citationStyle?: 'configured' | 'numbered';
    figureFormat?: 'original' | 'png' | 'tiff';
    assetDir?: string;
    package?: 'zip' | 'pmc' | 'meca';
    packageName?: string;
    /** Requires a composed revision. PDF becomes a companion or part of the archive. */
    withPdf?: boolean;
    /** JATS only. Produces a separate local crossref.xml companion. */
    crossref?: {
      name: string;
      email: string;
      registrant: string;
      timestamp: string;
      resourceUrl: string;
      batchId?: string;
    };
  };
  braille?: {
    code?: 'ueb' | 'fr' | 'es';
    grade?: 1 | 2;
    mathCode?: 'nemeth' | 'latex';
    cellsPerLine?: number;
    linesPerPage?: number;
    duplex?: boolean;
    omitImplicitTitle?: boolean;
  };
  page?: number;
  region?: {x:number;y:number;width:number;height:number};
  dpi?: number;
  quality?: number;
  maxBytes?: number;
  embedFonts?: boolean;
}

/** Read the open manuscript as Braille before or after print layout. */
export interface BraillePageOptions {
  lang?: string;
  braille?: Omit<NonNullable<ExportOptions['braille']>, 'duplex'>;
  /** Fallback title when the source has an ID distinct from its filename. */
  sourceId?: string;
  /** Use the host's formatted citations in book.json, including their locations. */
  suppliedCitations?: boolean;
}

export interface Companion {
  name: string;
  mime: string;
  size: number;
}

/** What a file of the EPUB archive is. */
export type EpubFileKind = 'image' | 'font' | 'text' | 'style' | 'script' | 'video' | 'other';

/** One file of the archive. */
export interface EpubWeightEntry {
  path: string;
  /** Bytes as stored in the archive (compressed). */
  bytes: number;
  /** Bytes once unpacked. */
  size: number;
  kind: EpubFileKind;
}

/** The weight of a written EPUB and what it costs to deliver (#1882). */
export interface EpubWeightReport {
  totalBytes: number;
  fileCount: number;
  /** The heaviest files, the heaviest first (`delivery.heaviest` of them). */
  heaviest: EpubWeightEntry[];
  /** Stored bytes by kind of file. */
  byKind: Record<EpubFileKind, number>;
  /** The pictures made lighter for the EPUB (`epubGeneration.images`). */
  images: {
    changed: number;
    /** Of them, written in another format (WebP as JPEG or PNG). */
    converted: number;
    savedBytes: number;
    changes: { fileId: string; before: number; after: number; fromType: string; toType: string }[];
  };
  /** The store's delivery fee and the royalty left at each list price. */
  delivery: EpubDeliveryEstimate;
  /** Over `delivery.warnAboveMb`. */
  overLimit: boolean;
}
