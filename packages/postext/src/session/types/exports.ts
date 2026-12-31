// Options of an export and the files that go with it.

export interface ExportOptions {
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
