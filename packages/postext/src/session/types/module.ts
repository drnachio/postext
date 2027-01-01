// The module a session runs on and what its build can do.
import type { Format } from './primitives.js';

/** The transport is identical for a supplied WASM instance and N-API add-on. */
export interface SessionABI {
  readonly memory: { readonly buffer: ArrayBuffer };
  px_version(): number;
  /** Present only on the split web build. The host calls this after linking. */
  px_writers_linked?(): void;
  px_new(): number;
  px_close(handle: number): number;
  px_prepare(handle: number, size: number): number;
  px_call(handle: number, headerBytes: number): number;
  px_len(handle: number): number;
  px_data(handle: number): number;
}

/** Counts in a validated, retained PVDT v1 document. */
export interface CompactInfo {
  /** Only valid in the creating session until close or successful replacement. */
  archive: number;
  version: 1;
  checksum: boolean;
  byteLength: number;
  stringCount: number;
  f64Count: number;
  deltaIntCount: number;
  pages: number;
  blocks: number;
}
export interface Capabilities {
  /** Select CSS weight order or the nearest static cut when opening a document. */
  fontMatching?: boolean;
  /** Allows automatic proof faces only if the requested text families are all unavailable. */
  requestedFonts?: boolean;
  /** The session accepts the editing view on open. */
  editingLayout?: boolean;
  /** Supports independent, retained PVDT queries when present. */
  compactVdt?: 1;
  /** `documentTree` and `pageTree` are available. */
  documentTree?: boolean;
  /** `treeChanges` writes only the pages that changed since a reading. */
  treeChanges?: boolean;
  /** The sources and features that the module was built from. */
  build?: string;
  /** A face can come in files split by `unicodeRange`. */
  fontRanges?: boolean;
  /** `book.json` gives a chapter what the rest of its book has. */
  bookContext?: boolean;
  /** `placeInBook` moves an open document in its book. */
  placeInBook?: boolean;
  /** A session can close its document and open another one. */
  closeDocument?: boolean;
  /** True if this build can open IDML without a host converter. */
  idmlImport?: boolean;
  /** Named module queries, placed modules and continuation mark reservations. */
  composedModules?: boolean;
  /** Generated contents rows include their source and the current destination. */
  contentsEntries?: boolean;
  /** Optional page design projection and section reading roles. */
  pageDesigns?: boolean;
  /** Review design text by configuration owner. */
  contentInConfig?: boolean;
  /** First mentions, printed caption labels and the origin of moved resources. */
  mediaNotices?: boolean;
  /** Read Markdown conversions and empty captions on demand. */
  contentNotices?: boolean;
  /** Pictures cut in nine whose insets do not fit. */
  sliceNotices?: boolean;
  /** Composed pages without a folio or a running head that their siblings draw. */
  furnitureNotices?: boolean;
  /** Frames that cover each other or run past what holds them, and decoration over their words. */
  overlapNotices?: boolean;
  /** Callout overflow diagnostics include the column and excess in layout pixels. */
  calloutOverflow?: boolean;
  /** Inspect apparent directives and embeds printed as literal text. */
  markupNotices?: boolean;
  /** Findings of the lines, names, written forms, contents and settings. */
  textNotices?: boolean;
  /** Inspect one video without loading any playback bytes. */
  videoArtwork?: boolean;
  /** Check compact project media declarations during open. */
  bundleMedia?: boolean;
  /** Query fitted frame lettering without loading the complete page. */
  frameText?: boolean;
  /** Callout geometry, title and label lines and authored field addresses. */
  calloutFields?: boolean;
  /** Group geometry and revision-scoped columnNotices are available. */
  columnGroups?: boolean;
  /** Reserved side slots and typed side-column configuration diagnostics. */
  sideColumns?: boolean;
  /** Detached initials, opening decisions, previews and font fallback selection. */
  paragraphOpenings?: boolean;
  /** Targeted tab queries, glyph detail and unplaced field previews. */
  tabStops?: boolean;
  /** Ruby bases, shaped pronunciations and speculative reading geometry. */
  rubyReadings?: boolean;
  /** Positioned predictions, code frames and vertical typography on detailed lines. */
  previewGlyphs?: boolean;
  /** Named target queries can return the placed fragment and its printed folio. */
  referencePlacement?: boolean;
  /** Authored link targets on detailed glyph runs, including predictions. */
  runLinks?: boolean;
  /** Logical text for labels, formulas and swatches in detailed lines. */
  accessibleObjects?: boolean;
  /** Typed word cuts, indexed findings and opt-in content review. */
  wordDivisions?: boolean;
  /** Inspect unrecognized settings before loading fonts or composing. */
  unknownConfigKeys?: boolean;
  /** Insertion point inside an editable block. */
  caretAt?: boolean;
  version: number;
  /** Exposes equation runs and the targeted MathML operation. */
  equations?: boolean;
  /** Read embosser pages or PEF without composing for print. */
  braillePages?: boolean;
  /** Translate print runs, normalize prose and wrap braille cells without a document. */
  brailleText?: boolean;
  /** The web build can attach the publication module to this instance. */
  writersPending?: boolean;
  /** EPUB cover files and the size and delivery report. */
  epubReport?: boolean;
  /** Accept image bytes with an EPUB export. */
  epubCoverData?: boolean;
  /** Emit a document with only the selected page. */
  pageDocument?: boolean;
  /** Check a printed revision without exporting its document tree. */
  printChecks?: boolean;
  /** The writer accepts the ordered selection and version of a course. */
  courseOptions?: boolean;
  /** HTML exports accept a page layout and a sequence of variants. */
  htmlVersions?: boolean;
  /** The document can be opened for InDesign conditional text. */
  idmlConditions?: boolean;
  formats: Format[];
  /** These formats can be exported immediately after open(). */
  manuscriptFormats?: Format[];
  maxHeader: number;
  maxInput: number;
  /** Apply bundled fonts only to families absent from the host. */
  bundledFallbacks?: boolean;
  /** Inspect a diagram at book scale without changing the open document. */
  diagramPreview?: boolean;
  /** Return full-precision drawing items or request host label measurements. */
  diagramRender?: boolean;
  /** Parse standalone source into a diagram or an editor diagnostic. */
  diagramParse?: boolean;
  /** Fit the paths and type of a Verovio system with the session's faces. */
  scoreSystem?: boolean;
  /** Return printed exercise style ids in the order selected by layout. */
  printedExerciseStyles?: boolean;
  /** Read family and literal names from the current edition. */
  citedNames?: boolean;
  /** Boundary offsets within Thai, Lao, Khmer and Myanmar words. */
  wordListBreaks?: boolean;
  /** Measure parsed text without opening or editing the document. */
  measureParagraph?: boolean;
  /** Standalone drawings and MathML. */
  formula?: boolean;
  /** Standalone editable Office Math, also available before writers load. */
  formulaOmml?: boolean;
  /** Apply the same CJK classifier that design frames use. */
  usesCjkCells?: boolean;
  /** Standalone dictionary queries, independent of any open document. */
  hyphenate?: boolean;
  /** Story hand-off between independently composed chapters. */
  storyJumps?: boolean;
  bundledFonts: boolean;
  pressProfiles: boolean;
}
