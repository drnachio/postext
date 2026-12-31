// Opening, composing and editing a document.
import type { Rect, Block, SourceRange } from './primitives.js';

export interface FontOptions {
  family?: string;
  weight?: number;
  italic?: boolean;
  index?: number;
  axes?: Record<string, number>;
  redistributable?: boolean;
  /** The characters of a file of a face split by range, as CSS writes them.
   *  Check capabilities().fontRanges. */
  unicodeRange?: string;
}
export interface OpenOptions {
  /** Publish at least two declared variants on one HTML page, in order.
   *  Compose the initial version, then call nextHtmlVersion() before
   *  composing each subsequent one. This project remains read-only. */
  htmlVersions?: readonly string[];
  /** Choose before layout whether an IDML file contains hidden versions
   *  as conditional text or just the current version. */
  idmlConditions?: 'all' | 'active';
  /** Check top-level media files and posters on bundle or project input.
   * Check capabilities().bundleMedia first. Leave off for editor resources. */
  bundleMedia?: boolean;
  locale?: string;
  config?: object;
  strictFonts?: boolean;
  /** Add bundled families not registered by the caller when opening this
   *  document. Check capabilities().bundledFallbacks. */
  bundledFallbacks?: boolean;
  /** Preserve typed spaces and empty paragraphs in an editing view. */
  editing?: boolean;
  /** Prefer the requested slant, then use the nearest weight (default) or CSS weight order. */
  fontMatching?: 'nearest' | 'css';
  /** Registered faces are eligible by default. Declared limits fallback to the style's families.
   *  Requested permits an automatic substitute only if the requested text families are all
   *  unavailable. Check capabilities().requestedFonts. */
  fontFallback?: 'declared' | 'registered' | 'requested';
  projectFonts?: boolean;
  /** Fields that the front matter of the first chapter leaves out, for a
   * bundle or project. Check capabilities().closeDocument first. */
  metadata?: object;
  maxPages?: number;
  maxPasses?: number;
}
export interface DocumentInfo {
  name: string;
  locale: string;
  chapters: number;
  revision: number;
  configVersion: number;
  fonts: number;
  dpi: number;
}
/** A bare IDML lists one document with the empty member name. */
export interface IdmlMembers {
  documents: string[];
  indd: string[];
  fonts: string[];
}
export interface IdmlOpenOptions extends OpenOptions {
  /** Exact member name, required for a delivery with several documents. */
  document?: string;
  name?: string;
  layout?: 'auto' | 'flow' | 'pages';
  conditions?: 'when' | 'visible' | 'all';
  changes?: 'accept' | 'reject';
  hiddenLayers?: boolean;
  hiddenObjects?: boolean;
  pasteboard?: boolean;
  nonPrinting?: boolean;
  masters?: boolean;
}
export interface IdmlDocumentInfo extends DocumentInfo {
  /** Conversion findings only. Layout diagnostics are available after compose(). */
  idml: {
    layout: 'pages' | 'flow';
    reason: string;
    report: {
      verdict: 'faithful' | 'approximate' | 'lossy';
      findings: Array<{id: string; severity: 'info' | 'warning' | 'loss'; message: string; count: number; examples: string[]}>;
      styles: Array<{style: string; paragraphs: number; target: string; reason: string}>;
      counts: {
        pages: number; stories: number; paragraphs: number; characters: number;
        pictures: number; tables: number; footnotes: number; hyperlinks: number;
        indexMarks: number; templates: number; info: number; warnings: number; losses: number;
      };
    };
    fonts: Array<{family: string; styles: Array<{
      name: string; weight: number; italic: boolean; characters: number; file?: string;
    }>}>;
    missingLinks: Array<{name: string; uri: string; uses: number}>;
    package?: {document: string; documents: string[]; links: string[]; fonts: number};
  };
}
export interface Summary {
  revision: number;
  pages: number;
  spreads: number;
  diagnostics: number;
  statistics: {
    parsedBlocks: number;
    parsedChapters: number;
    measured: number;
    reusedParagraphs: number;
    passes: number;
    composedPages: number;
    reusedPages: number;
    converged: boolean;
  };
}
export interface Edit {
  chapter: number;
  start: number;
  end: number;
  /** Defaults to UTF-16, the indexing unit of JavaScript strings. */
  unit?: 'utf16' | 'utf8';
  /** Set this on delayed updates to reject edits prepared for an old revision. */
  revision?: number;
  text: string;
}
export interface Update extends Summary {
  reflow: 'unchanged' | 'paragraph' | 'region' | 'publication';
  before: SourceRange;
  after: SourceRange;
  damage: Array<{ page: number; bounds: Rect; block: Block | null }>;
  removedPages: readonly [number, number];
}
export interface SourceBlock {
  block: Block;
  kind: string;
  source: SourceRange | null;
  text: string;
  attrs: Record<string, string>;
  locations: Array<readonly [page:number, fragment:number]>;
}
export interface ReferenceTarget {
  block: Block;
  /** Zero-based in this revision. Null for a known, unplaced target. */
  location?: readonly [page: number, fragment: number] | null;
  /** Printed folio of the placed fragment when placement was requested. */
  pageLabel?: string | null;
  title: string;
  number: string;
  label: string;
}
export interface SessionFont {
  id: number;
  family: string;
  index: number;
  weight: number;
  italic: boolean;
  postscript: string | null;
  unitsPerEm: number;
}
