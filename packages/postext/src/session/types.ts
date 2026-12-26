/** The transport is identical for a supplied WASM instance and N-API add-on. */
export interface SessionABI {
  readonly memory: { readonly buffer: ArrayBuffer };
  px_version(): number;
  px_new(): number;
  px_close(handle: number): number;
  px_prepare(handle: number, size: number): number;
  px_call(handle: number, headerBytes: number): number;
  px_len(handle: number): number;
  px_data(handle: number): number;
}

export type Point = readonly [x: number, y: number];
export type Rect = readonly [x: number, y: number, width: number, height: number];
export type Block = readonly [chapter: number, block: number];
export type Color = readonly [red: number, green: number, blue: number, alpha: number];
export type Offset = { utf8: number; utf16: number };
export type Position = {chapter: number} & ({ utf8: number } | { utf16: number });
export type SourceRange = { chapter: number; start: Offset; end: Offset };
export type Affinity = 'upstream' | 'downstream';
export type Writing = 'horizontal-tb' | 'vertical-rl' | 'vertical-lr';
export type Format = 'pdf' | 'html' | 'html-flow' | 'epub' | 'epub-fixed' | 'svg' | 'png' | 'jpeg' | 'webp' | 'scorm' | 'brf' | 'pef' | 'jats' | 'bits' | 'docx' | 'docx-semantic' | 'docx-facsimile' | 'idml';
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
  /** Supports independent, retained PVDT queries when present. */
  compactVdt?: 1;
  /** `documentTree` and `pageTree` are available. */
  documentTree?: boolean;
  /** `treeChanges` writes only the pages that changed since a reading. */
  treeChanges?: boolean;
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
  formats: Format[];
  /** These formats can be exported immediately after open(). */
  manuscriptFormats?: Format[];
  maxHeader: number;
  maxInput: number;
  bundledFonts: boolean;
  pressProfiles: boolean;
}
export interface FontOptions {
  family?: string;
  weight?: number;
  italic?: boolean;
  index?: number;
  axes?: Record<string, number>;
  redistributable?: boolean;
}
export interface OpenOptions {
  /** Check top-level media files and posters on bundle or project input.
   * Check capabilities().bundleMedia first. Leave off for editor resources. */
  bundleMedia?: boolean;
  locale?: string;
  config?: object;
  strictFonts?: boolean;
  /** Prefer the requested slant, then use the nearest weight (default) or CSS weight order. */
  fontMatching?: 'nearest' | 'css';
  /** Registered faces are eligible by default. Declared limits fallback to the style's families. */
  fontFallback?: 'declared' | 'registered';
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
/** Positions in document pixels within a line. Add the line origin to x,
 * then apply the fragment transform to get a position on the page. */
export interface TabPlacement {
  /** UTF-16 offset in displayed paragraph text. Literal repeats may share an offset. */
  offset: number;
  /** Stop position including the paragraph indent. */
  at: number;
  align: 'start' | 'end' | 'center' | 'decimal';
  /** Logical start and end of the gap, excluding indentation. */
  start: number;
  end: number;
  /** Physical left edge after bidi reordering. */
  x: number;
  /** Null for previews or when there is no exact Markdown span. */
  source: SourceRange | null;
  /** Decorative ink. Rules carry empty text. The logical start and visual x can differ. */
  leader: { kind: 'text' | 'rule'; text: string; start: number; x: number; width: number } | null;
}
/** A shaped fragment of the pronunciation. Clusters and source fields
 * in these glyphs address local reading text, never the chapter. */
export interface ReadingPart {
  /** Rendered string after any configured kana substitution. */
  text: string;
  /** Physical displacement from the containing line's aligned origin. */
  origin: Point;
  /** Inline offset from the base and signed displacement from its baseline. */
  dx: number;
  dy: number;
  upright: boolean;
  writing: Writing;
  rtl: boolean;
  advance: number;
  /** Cross-axis baseline relative to this part's own origin. */
  baseline: number;
  height: number;
  runs: Run[];
  glyphs: Glyph[];
}
/** One placed pronunciation. Distances are document pixels. */
export interface RubyReading {
  /** Original reading, independent of the displayed glyphs. */
  text: string;
  language: string;
  /** One-based paragraph ordinal. Paired characters can share an id. */
  id: number;
  /** UTF-16 interval in the displayed paragraph, end exclusive. */
  base: readonly [number, number];
  /** Original chapter range of the base. Null in previews and generated text. */
  source: SourceRange | null;
  group: boolean;
  jukugo: boolean;
  position: 'over' | 'under' | 'right';
  /** Start of the allocated base along the inline axis, relative to the line. */
  start: number;
  width: number;
  /** Natural advance of the base before making space for the reading. */
  baseWidth: number;
  /** Width used by the 1.x interchange, including line-edge adjustments. */
  exchangeBaseWidth: number;
  readingWidth: number;
  inset: number;
  tracking: number;
  /** Union of the parts' ink in physical axes relative to the aligned line origin. */
  ink: Rect | null;
  parts: ReadingPart[];
}
/** Only present flags are transmitted. A free joint may be hyphenated without a division. */
export interface WordBreakInfo {
  wordDivided?: 'syllable' | 'character';
  wordOverflow?: boolean;
  numberOverflow?: boolean;
  hardHyphen?: boolean;
}
/** Extra properties when glyphs are requested. All indices are zero-based. */
export interface LineDetail {
  /** Present for lines with atomic boxes. Offsets always index the original text. */
  accessibleText?: string;
  glyphs?: Glyph[];
  runs?: Run[];
  /** Vertical lines only. Same coordinate space as baseline, which remains the central axis. */
  alphabeticBaseline?: number;
  /** Stroke rectangles in fragment coordinates, or local coordinates for a preview. */
  overlines?: { bounds: Rect; color: Color }[];
  /** One decoration per visible part of a backtick span, in paint order. */
  codeBoxes?: CodeBox[];
}
export interface PreviewLine extends WordBreakInfo, LineDetail {
  /** Physical displacement after indentation, before positioning the local glyphs. */
  alignment?: number;
  /** Present with glyph detail. */
  writing?: Writing;
  /** Local to the proposed paragraph. Source is null until committed. */
  readings?: RubyReading[];
  text: string;
  /** Predicted fields have no committed source span. */
  tabs?: TabPlacement[];
  offset: number;
  advance: number;
  height: number;
  baseline: number;
  rtl: boolean;
  hyphenated: boolean;
}
/** Placed initials refer to the fragment's line indices. A preview uses unplaced lines. */
export interface ParagraphOpening<T = number> {
  /** Null when the initial was declined. Consult the notice for the reason. */
  initial: {
    letter: T;
    hanging: T | null;
    /** Source consumed by the opening, including punctuation. Null in a preview. */
    source: SourceRange | null;
    /** UTF-16 range in the original plain paragraph. */
    plain: readonly [number, number];
    lines: number;
    /** One-based body line whose baseline the initial shares. */
    sink: number;
    reserve: number;
    room: number;
    rise: number;
    /** The complete first word and its remaining UTF-16 length in the body. */
    word: string;
    wordRest: number;
    unavailableFamily: string | null;
  } | null;
  notice: { reason: string; handling: 'reserve' | 'shrink' | 'skip' | null; lines: number | null } | null;
}
export interface Preview {
  revision: number;
  block: Block;
  preservesFlow: boolean;
  depth: number;
  lines: PreviewLine[];
  opening?: ParagraphOpening<PreviewLine>;
}
export type Glyph = readonly [
  gid: number, cluster: number, endCluster: number, sourceStart: number, sourceEnd: number,
  x: number, y: number, advance: number, pen: number,
];
/** Inline object. The label uses the chip's own coordinates. */
export interface InlineBox {
  /** Logical label, blank field description, or colour name. Omitted on code frames. */
  accessibleName?: string;
  kind?: 'label' | 'swatch' | 'other';
  style: string;
  field: string | null;
  attributes: Readonly<Record<string, string>>;
  bounds: Rect;
  transform: readonly [number, number, number, number, number, number];
  size: number;
  width: number;
  ascent: number;
  descent: number;
  marginLeft: number;
  marginRight: number;
  paddingX: number;
  borderWidth: number;
  borderRadius: number;
  background: Color;
  borderColor: Color;
  label: Line | null;
}
/** Resolved math in a glyph projection. Intrinsic width can exceed a display run's advance. */
export interface Equation {
  tex: string;
  display: boolean;
  labels: string[];
  error: string | null;
  unknownMacros: string[];
  /** Both delimiters in the owning chapter. Null for local resource fields. */
  source: SourceRange | null;
  width: number;
  height: number;
  ascent: number;
  depth: number;
  scale: number;
  viewBox: Rect;
  /** View box into the line's drawing group, before any fragment transform. */
  transform: readonly [number,number,number,number,number,number];
  bounds: Rect;
}
/** One code frame. Its text belongs to the enclosing line, including spaces. */
export interface CodeBox {
  /** Half-open UTF-8 byte interval in the line text. */
  bytes: readonly [number, number];
  /** Half-open interval of visual runs in that line. */
  runs: readonly [number, number];
  /** Painted inline distance from the aligned origin. */
  start: number;
  /** Logical prefix before justification and reordering. */
  naturalStart: number;
  /** Relative to the aligned line for predictions, in fragment coordinates after placement. */
  frame: InlineBox;
}
export interface Run {
  /** Reduced capital glyphs. Editable code keeps its original case in line.text. */
  smallCaps?: true;
  /** Horizontal group within one upright vertical cell (tate-chu-yoko). */
  combined?: true;
  /** Authored destination. Apply the application's activation policy before using it. */
  href?: string;
  /** Index into the enclosing line's readings. Fallback runs can share one base. */
  readingIndex?: number;
  /** A painted leader has a zero-length byte range in the logical line. */
  leader?: true;
  chip?: InlineBox;
  equation?: Equation;
  glyphs: readonly [number, number];
  bytes: readonly [number, number];
  font: number;
  size: number;
  weight: number;
  italic: boolean;
  color: Color;
  level: number;
  scale: Point;
  rotation: number;
  advance: number;
  start: number;
  underline: boolean;
  strike: boolean;
  ink: Rect | null;
}
/** Upright paths in the fragment's coordinates. The tick has round caps and joins. */
export interface TaskBox {
  checked: boolean;
  color: Color;
  bounds: Rect;
  stroke: number;
  /** Centerline of the inset outline. */
  outline: Rect;
  tick: readonly [Point, Point, Point] | null;
}
export interface Line extends WordBreakInfo, LineDetail {
  role: string;
  /** Present on a drawn task label even if glyphs were not requested. */
  taskBox?: TaskBox;
  /** Zero-based logical position of a table cell. */
  cell?: readonly [row: number, column: number];
  text: string;
  bounds: Rect;
  source: SourceRange | null;
  origin: Point;
  advance: number;
  baseline: number;
  writing: Writing;
  rtl: boolean;
  hyphenated: boolean;
  overfull: boolean;
  spaceRatio: number | null;
  letterSpacing?: number;
  tracking: number;
  glyphCount: number;
  /** Present with glyph detail on lines containing ruby. */
  readings?: RubyReading[];
  /** Present with glyph detail on lines containing aligned fields. */
  tabs?: TabPlacement[];
}
/** A single video's playback policy, links and print artwork. */
export type Video = import('../vdt/resources.js').VDTResourceVideo;

export interface Image {
  kind: 'image';
  id: string;
  bounds: Rect;
  alt: string;
  decorative: boolean;
  file: string | null;
  crop: Rect | null;
  /** Pieces to paint instead of the whole picture, each in its own place. */
  slices?: Array<{ bounds: Rect; crop: Rect | null }>;
  intrinsic: readonly [number, number] | null;
}
export interface Table {
  kind: 'table';
  bounds: Rect;
  rows: number;
  columns: number;
  headerRows: number;
  rules?: {kind: 'none' | 'grid' | 'horizontal' | 'outer' | 'other'} | {kind: 'booktabs'; rects: Rect[]};
  stroke?: Color;
  strokeWidth?: number;
  cells: Array<{row: number; column: number; rowSpan: number; columnSpan: number; bounds: Rect; text: string;
    sourceColumn?: number | null; image?: Image | null;
    alignment?: 'start' | 'end' | 'left' | 'right' | 'center' | 'justify';
    header: boolean; lines: readonly [number,number]; fill: Color}>;
}
/** Navigation entry from the converged outline. Valid on the page revision. */
export interface ContentsEntry {
  /** Heading or divider in the authored source. */
  target: Block;
  source: SourceRange | null;
  /** A divider without its own page points to the first following placement. */
  destination: {page: number; fragment: number; block: Block} | null;
  /** Zero identifies a part, one through six identify headings. */
  level: number;
  numbered: boolean;
  title: string;
  number: string;
  subtitle: string | null;
  label: string | null;
  /** Decorative leader text, excluded from copy and source selection. */
  leader: string | null;
}
/** Physical portion of one authored column group. Empty slots remain addressable. */
export interface ColumnGroup {
  /** Opening source fence. */
  block: Block;
  /** Complete fenced passage across continuations. */
  source: SourceRange | null;
  /** Independent streams keep their physical slots across breaks. */
  parallel: boolean;
  continued: boolean;
  narrow: boolean;
  /** Slot bounds and half-open page fragment ranges in flow order. */
  columns: Array<{ bounds: Rect; children: readonly [start: number, end: number] }>;
  rules: Array<{ bounds: Rect; color: Color }>;
}

/** Geometry of one piece of a callout, in the fragment's local coordinates.
 *  Apply the fragment transform once. Label and title indices refer to
 *  the session line query. Use Line.source for a directly addressable line. */
export interface CalloutFrame {
  style: string;
  /** Present on frames containing groups when columnGroups is supported. */
  groups?: ColumnGroup[];
  /** Present when capabilities().calloutFields is true. */
  backing?: Rect;
  body: Rect;
  background: Color;
  border: readonly [Color,number] | null;
  /** Corner radius of the box. */
  radius?: number;
  /** Paths to paint instead of the box when a rounded rectangle is not enough. */
  shapes?: BoxShape[];
  stripe: readonly [Rect,Color] | null;
  /** Paths to paint instead of the stripe when a round corner cuts it. */
  stripeShapes?: BoxShape[] | null;
  /** Half-open interval of child fragment indices on this page. */
  children: readonly [start: number, end: number];
  title: string;
  /** Original display-only header. Query lines by titleField for authored sources. */
  header: Line[];
  titleField?: {
    firstLine: number;
    lineCount: number;
    /** Original note, even in a numbered title. Generated headings have no direct line map. */
    source: SourceRange | null;
    direct: boolean;
  };
  label?: {
    line: number;
    placed: Line;
    bounds: Rect;
    background: Color;
    source: SourceRange | null;
    direct: boolean;
    rule: { bounds: Rect; color: Color } | null;
    /** Its own ink. A tab joined to the box is part of its shapes. */
    surface?: BoxSurface | null;
  } | null;
}

export interface Fragment {
  callout?: CalloutFrame;
  contents?: ContentsEntry;
  opening?: ParagraphOpening;
  block: Block;
  /** Generated paragraphs share the source owner and have their own ordinal per revision. */
  generated?: {
    ordinal: number;
    kind: 'bibliographyHeading' | 'bibliographyEntry' | 'citationNote' | 'contents' | 'statement' | 'other';
    key: string | null;
    before: boolean;
  };
  parent: number | null;
  kind: string;
  role: string;
  level?: number;
  note?: string;
  bounds: Rect;
  column: number;
  source: SourceRange | null;
  language: string;
  anchor: string | null;
  firstLine: number;
  last: boolean;
  floating: boolean;
  transform: readonly [number,number,number,number,number,number];
  lines: Line[];
  object: Image | Table | {kind:'vector';bounds:Rect;alt:string} | null;
}
/** Stable only within a particular snapshot. */
export interface FrameAddress {
  chapter: number;
  id: string;
}

/** A single frame decoration in the current revision. */
export interface FrameTextHit {
  field: 'label' | 'title';
  /** Zero for the tab, otherwise the zero-based title line. */
  line: number;
  /** Fitted, turned advance envelope in page coordinates. */
  bounds: Rect;
  /** The complete attribute value, or null for a design default. */
  source: SourceRange | null;
}

export type FramePathSegment =
  | readonly ['M' | 'L',number,number]
  | readonly ['Q',number,number,number,number]
  | readonly ['C',number,number,number,number,number,number]
  | readonly ['Z'];

/** Ink of a shape: one colour, or a gradient along its line or its circle. */
export type ShapeInk = Color | {
  kind: 'linear'; from: Point; to: Point; stops: Array<readonly [offset: number, color: Color]>;
} | {
  kind: 'radial'; center: Point; focal: Point; radius: number; stops: Array<readonly [offset: number, color: Color]>;
};

/** One filled path of a box, in the coordinates of its bounds. */
export interface BoxShape {
  path: FramePathSegment[];
  fill: ShapeInk | null;
  evenOdd: boolean;
}

/** The ink of a box. Paint `shapes` in order when there are any: `fill`,
 *  `border` and `radius` then describe the nearest rounded rectangle. */
export interface BoxSurface {
  fill: Color;
  border: readonly [Color,number] | null;
  radius?: number;
  shapes?: BoxShape[];
}

/** A physical view of a template frame. Distances are document pixels. */
export interface ComposedFrame extends FrameAddress {
  name: string;
  configPath: string;
  style: string | null;
  fence: Block | null;
  source: SourceRange | null;
  /** Before rotation, followed by the physical envelope after rotation. */
  rect: Rect;
  bounds: Rect;
  writing: Writing;
  rotate: number;
  layer: number;
  scale: number;
  overflow: number;
  transform: Fragment['transform'];
  contentTransform: Fragment['transform'];
  /** Half-open ranges refer to the owner page, even on a facing view. */
  ownerPage: number;
  columns: readonly [number, number];
  fragments: readonly [number, number];
  /** Translation from physical coordinates on the owner to this page. */
  offset: Point;
  continuedFrom: FrameAddress | null;
  continuesTo: FrameAddress | null;
  /** Unturned page coordinates with fit applied. Use transform for every panel item. */
  panel?: {
    /** `outline` is the outer edge, empty for a plain rectangle. */
    surfaces: Array<BoxSurface & {bounds: Rect; outline: FramePathSegment[]}>;
    label: Line | null;
    title: Line[];
  };
  /** Generated lines in unscaled frame coordinates, without manuscript ranges. */
  marks?: Line[];
  /** A reservation can hold more or fewer lines after the folio is known. */
  markBoxes?: Array<{ incoming: boolean; lines: readonly [number, number]; bounds: Rect }>;
}

/** A reusable instance in a page template. Only a deferred instance lacks boxes. */
export interface ComposedModule {
  name: string;
  template: string;
  configPath: string;
  first: Block;
  last: Block;
  source: SourceRange | null;
  attrs: Record<string, string>;
  attrSources: Record<string, SourceRange>;
  /** Physical page coordinates, before clipping. */
  rect: Rect | null;
  /** Logical coordinates of the entire design, including both sides of a spread. */
  flowRect: Rect | null;
}

export interface ComposedPage {
  template: string;
  configPath: string;
  /** Fence ordinal within the source chapter. */
  index: number;
  first: Block;
  last: Block;
  source: SourceRange | null;
  attrs: Record<string, string>;
  attrSources: Record<string, SourceRange>;
  continuation: number;
  half: 0 | 1 | null;
  facingPage: number | null;
  frames: ComposedFrame[];
  /** Assigned to this sheet. Query a later instance by name with session.module(). */
  modules?: ComposedModule[];
  /** Number of instances deferred to later sheets. */
  pendingModules?: number;
  /** Indices in frames, back to front. */
  paintOrder: number[];
  /** Exchange order. Skip frames owned by another page when reading text. */
  readingOrder: number[];
}
/** One group of authored design texts classified by the native configuration review. */
export interface ContentInConfig {
  kind: 'contentInConfig';
  path: string;
  ownerId?: string;
  value: string;
  used: '';
  count: number;
  chars: number;
  /** Up to twenty element paths. The count includes omitted paths. */
  elements: string[];
}

export type DesignElement = { id: string | null; bounds: Rect } & (
  | {
    kind: 'text';
    /** Half-open range into the opener fragment's lines or the designed contents lines. */
    lines: readonly [number, number];
    truncated: boolean;
    /** A leader replaces one space. Its position is in UTF-8 bytes. */
    leader: { at: number; text: string } | null;
  }
  | { kind: 'box' | 'rule'; color: Color }
  | { kind: 'other' }
);

export interface DesignSpan {
  /** Half-open UTF-16 range within the resolved design text. */
  start: number;
  end: number;
  bold: boolean;
  italic: boolean;
  underline: boolean;
  strike: boolean;
  /** Authored value. Validate destinations before following them. */
  link: string | null;
}

export type SectionContent =
  | { kind: 'heading'; level: number; text: string; spans: DesignSpan[] }
  | { kind: 'paragraph'; text: string; spans: DesignSpan[] }
  | { kind: 'figure'; alt: string }
  | { kind: 'other' };

export interface RunningElement {
  kind: 'text' | 'box' | 'rule' | 'image';
  id: string | null;
  slot: 'header' | 'footer' | 'other';
  owner: { kind: 'document' } | { kind: 'heading'; index: number } | { kind: 'template'; path: string };
  /** Element index within the source slot, including inactive siblings. */
  ordinal: number;
  /** JSON pointer into the selected configuration. */
  path: string;
  bounds: Rect;
  clip: boolean;
  panel: { fill: Color; stroke: Color; border: number; radius: number } | null;
  /** Half-open range into the same page's decorations. */
  decorations: readonly [number, number];
  /** Editorial content on a standalone opener. Null for repeated furniture. */
  content: SectionContent | null;
}

/** Geometry and reading order for one physical page in an immutable revision. */
export interface PageDesign {
  /** Effective role for running elements, including custom template names.
   * Older engines omit this field. Physical padding remains on the page. */
  role?: string;
  /** A dedicated picture sheet. The frame reserves space in flow while
   * image.bounds and image.crop describe the visible destination and source.
   * Omitted on ordinary sheets and by older engines. */
  plate?: {
    area: 'content' | 'trim' | 'bleed';
    fragment: number;
    frame: Rect;
    image: Image;
    /** Total magnification relative to the ordinary width-fitted image. */
    scale: number;
    band: { bounds: Rect; color: Color } | null;
  };
  revision: number;
  page: number;
  section: {
    block: Block;
    source: SourceRange | null;
    style: string;
    index: number;
    level: number;
    untilHeading: boolean;
  } | null;
  hidden: Array<{ fragment: number; block: Block; title: string; source: SourceRange | null }>;
  part: {
    block: Block;
    source: SourceRange | null;
    opening: number | null;
    number: string;
    title: string;
    titleSource: SourceRange | null;
    palette: Record<string, string>;
    style: string | null;
  } | null;
  /** Local to the owning fragment. Apply the fragment transform once. */
  partBand: { fragment: number; text: string; elements: DesignElement[] } | null;
  /** Printed lines, independent of the navigation row's reserved line. */
  contents: Array<{ fragment: number; elements: DesignElement[]; lines: Line[] }>;
  /** In design order, including unlabelled rules and decorative boxes. */
  running: RunningElement[];
}

export interface Page {
  /** Present only when requested from a module with pageDesigns. */
  design?: PageDesign;
  /** Present on sheets filled by an authored page template. */
  composed?: ComposedPage;
  revision: number;
  index: number;
  number: number;
  label: string;
  /** Resolved folio series. Older session binaries omit these details. */
  numberFormat?: string;
  /** Stable authored id on the opening sheet only. */
  id?: string;
  /** True also for an explicitly blank label. */
  explicitPageLabel?: boolean;
  /** Mandatory separator retained by the preceding chapter. */
  blankForForce?: true;
  /** Sheet used to align an opening on the requested side. */
  blankForParity?: true;
  /** A numbering directive supplied a new starting value on this sheet. */
  numberingRestart?: boolean;
  bounds: Rect;
  /** Physical sheet coordinates, including cut line insets. */
  trim: Rect;
  bleed: Rect;
  cropMarks: Array<readonly [Point, Point]>;
  content: Rect;
  background: Color;
  columns: Array<{
    index:number; band:number; spanning:boolean; bounds:Rect; flow:Rect; used:number; fragments:number[];
    /** Present and true when this column accepts side floats only. */
    reservedForFloats?: true;
  }>;
  fragments: Fragment[];
  notes: Array<{ bounds:Rect; column:number; fragments:readonly [number,number] }>;
  decorations: Array<Image | {kind:'fill';bounds:Rect;color:Color} | {kind:'text';line:Line}>;
}
export interface Caret {
  revision: number;
  block: Block;
  page: number;
  fragment: number;
  line: number;
  offset: Offset;
  affinity: Affinity;
  start: Point;
  end: Point;
  writing: Writing;
  rtl: boolean;
}
export type Motion = 'left' | 'right' | 'up' | 'down' | 'next' | 'previous'
  | 'wordStart' | 'wordEnd' | 'previousWordStart' | 'previousWordEnd'
  | 'lineStart' | 'lineEnd' | 'lineBefore' | 'lineAfter' | 'blockStart' | 'blockEnd' | 'textStart' | 'textEnd';
export interface Hit {
  page: number;
  /** Present when the fragment and caret belong to the other page of this spread. */
  ownerPage?: number;
  fragment: number;
  block: Block;
  bounds: Rect;
  source: SourceRange;
  target: {kind:'text';caret:Caret} | {kind:'cell';row:number;column:number}
    | {kind:'image' | 'fragment'} | {kind:'auxiliary';role:string};
}
export interface Highlight {
  selection: number;
  page: number;
  /** Logical fragment owner when the bounds are clipped onto the opposite page. */
  ownerPage?: number;
  fragment: number;
  line: number | null;
  block: Block;
  source: SourceRange;
  bounds: Rect;
  rtl: boolean;
}
/** Key review in declaration order. The display path uses a JSON pointer for
 * templates and label styles, and dotted paths for publication sections. */
export interface UnknownConfigKey {
  path: string;
  key: string;
  suggestion: string | null;
}
/** A trimmed source line printed as prose, with its zero-based physical page when placed. */
export interface MarkupNotice {
  kind: 'unknownDirective' | 'malformedEmbed';
  name: string;
  source: SourceRange;
  page: number | null;
}

/** Opening fence of a column group requiring attention. */
/** Lines of one paragraph that end badly. Words of an object name it and their part. */
export interface LineNotice {
  kind: 'stack' | 'citationBreak' | 'operatorBreak' | 'wordTie' | 'hyphenLadder' | 'lastWordDivided';
  lines: string[];
  source: SourceRange | null;
  page: number;
  /** The words, citation or sign that repeats or is parted. */
  text?: string;
  /** Side of the lines that has it. */
  edge?: 'start' | 'end';
  /** The divided last word. */
  word?: string;
  /** Hyphens in a row that the settings allow. */
  max?: number;
  resourceId?: string;
  part?: 'caption' | 'note' | { row: number; column: number } | null;
}
/** A name that the book does not have, or a note or caption out of place. */
export interface NameNotice {
  kind: string;
  name: string;
  /** The figure or table whose words have the name. */
  within: string | null;
  source: SourceRange;
  page: number | null;
}
/** A converted form, or a mark of a listing without its item. */
export interface WrittenNotice {
  kind: 'sectionBreak' | 'autolink' | 'referenceLink' | 'missingItem' | 'orphanItem' | 'noList'
    | 'mixedNumbering' | 'outOfOrder' | 'lineOutOfRange';
  language: string | null;
  source: SourceRange;
  page: number | null;
  number?: number;
  line?: number;
}
/** A group of the contents parted between columns. */
export interface ContentsNotice {
  title: string;
  columns: number;
  source: SourceRange;
  page: number;
}
/** A setting that the layout reads in another way. */
export interface SettingNotice {
  kind: string;
  path: string;
  value: string;
  used: string;
  suggestion?: string;
}
export type ColumnNotice = {
  source: SourceRange;
  page: number | null;
} & (
  | { kind: 'columnsFlowUnknown'; value: string }
  | { kind: 'columnsTooNarrow'; columns: number; widthPx: number }
);

/** A picture cut in nine whose insets are larger than the picture or its box. */
export interface SliceNotice {
  kind: 'imageSliceClamped';
  element: string | null;
  resourceId: string;
  axis: 'x' | 'y' | 'both';
  insetsMm: number;
  availableMm: number;
  page: number;
}

/** A composed page without a folio or a running head that most pages of its template and side draw. */
export interface FurnitureNotice {
  kind: 'folioMissing';
  template: string;
  elementId: string;
  slot: 'header' | 'footer' | 'decoration';
  /** The element prints the page number. */
  folio: boolean;
  side: 'recto' | 'verso';
  /** Pages of the same side that draw it, and the other pages that would. */
  drawnOn: number;
  siblings: number;
  source: SourceRange | null;
  page: number;
}

/** A change that clears an overlap. Paths are JSON pointers in the configuration. */
export type OverlapProposal =
  | { kind: 'layer'; path: string; value: number }
  | { kind: 'exclude'; path: string; value: 'push' }
  | { kind: 'move'; frame: string; dxMm: number; dyMm: number }
  | { kind: 'maxHeight'; path: string; valueMm: number }
  | { kind: 'continueNextPage'; path: string; value: 'next-page' }
  | { kind: 'minHeight'; path: string; valueMm: number; frame: string };

/** Two things that share a place on a composed page. */
export type OverlapNotice = {
  template: string;
  fenceIndex: number;
  /** Absent when both parts belong to the decoration. */
  frame: string | null;
  configPath: string | null;
  proposals: OverlapProposal[];
  source: SourceRange | null;
  page: number;
} & (
  | {
      kind: 'frameCovered';
      coveredBy: string;
      coveredByPath: string;
      overlapMm2: number;
      text: string | null;
      picture: string | null;
    }
  | {
      kind: 'frameOutsideArea';
      past: 'trim' | 'bleed' | 'frame' | 'group';
      /** The frame or the group that holds it. */
      target: string | null;
      excessMm: number;
      sides: Record<'top' | 'right' | 'bottom' | 'left', number | null>;
    }
  | {
      kind: 'decorationOverlap';
      element: string;
      elementPath: string;
      decorationText: string;
      text: string | null;
      overlapMm2: number;
    }
  | {
      kind: 'decorationPairOverlap';
      element: string;
      elementPath: string;
      withElement: string;
      withElementPath: string;
      overlapMm2: number;
      direction: 'up' | 'down' | 'left' | 'right';
      displacementMm: number;
      displacementPt: number;
    }
);

/** A converted Markdown object or an empty caption. Empty captions also appear in mediaNotices. */
export type ContentNotice = {
  resourceId: string;
  source: SourceRange;
  page: number;
} & (
  | { kind: 'gfmConverted'; construct: 'table' | 'image' }
  | { kind: 'emptyCaption'; label: string }
);

/** The page is the zero-based sheet of first use, the printed label or
 * the column left behind. A final unplaced mention has no page. */
export type MediaNotice = {
  resourceId: string;
  source: SourceRange;
  page: number | null;
} & (
  | { kind: 'rotateIgnoredVertical' | 'videoWithoutPoster' | 'videoWithoutUrl' }
  | { kind: 'videoUrlInvalid'; url: string }
  | { kind: 'emptyCaption'; label: string }
  | { kind: 'pictureBelowPrintSize'; scale: number; printWidthPx: number; widthPx: number; pageWidthPx: number }
  | { kind: 'resourceMoved'; emptyPx: number; emptyMm: number }
);

export interface Diagnostic {
  code: string;
  severity: 'info' | 'warning' | 'error';
  message: string;
  source: SourceRange | null;
  page: number | null;
  /** Zero-based column of the last fragment for calloutOverflow. */
  columnIndex?: number;
  /** Unsnapped excess in layout pixels for calloutOverflow. */
  overflowPx?: number;
  /** Source and reported percentages when code is sideColumnPercentClamped. */
  sideColumn?: { path: string; value: string; used: string };
  /** What the message names, such as the `family` of a font-substitution. */
  details?: Record<string, unknown>;
}
export interface IndexedDiagnostic extends Diagnostic {
  /** A placed line in the queried revision. Document findings have no line. */
  line: {page: number; fragment: number; line: number} | null;
}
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
export interface Companion {
  name: string;
  mime: string;
  size: number;
}
