// Findings about the manuscript, the settings and the layout.
import type { SourceRange } from './primitives.js';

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
