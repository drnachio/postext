// Internal types and segment flags for plain-text measurement and line breaking.

export type SegmentBreakKind =
  | 'text'
  | 'space'
  | 'zero-width-break'
  | 'soft-hyphen'
  | 'preserved-space'
  | 'tab'
  | 'zero-width-glue'
  | 'control'
  | 'hard-break';

export type WhiteSpaceMode = 'normal' | 'pre-wrap';

export interface PrepareOptions {
  whiteSpace?: WhiteSpaceMode;
  /** Prepare for a caller (Knuth–Plass) that breaks lines itself and only
   *  reads `segments`, `kinds`, and `widths`. The result must not be passed
   *  to `layoutNextLine`. */
  segmentWidthsOnly?: boolean;
}

export interface LayoutCursor {
  segmentIndex: number;
  graphemeIndex: number;
}

export interface LayoutLine {
  text: string;
  width: number;
  start: LayoutCursor;
  end: LayoutCursor;
}

// Segment flag byte layout: low 4 bits hold the kind code, upper bits hold
// line-breaking properties read by the greedy walker.
export const KIND_TEXT = 0;
export const KIND_SPACE = 1;
export const KIND_ZERO_WIDTH_BREAK = 2;
export const KIND_SOFT_HYPHEN = 3;
export const KIND_PRESERVED_SPACE = 4;
export const KIND_TAB = 5;
export const KIND_ZERO_WIDTH_GLUE = 6;
export const KIND_CONTROL = 7;
export const KIND_HARD_BREAK = 8;
export const KIND_BITS = 0x0F;

/** The line-break scan gave no break before this segment. */
export const FLAG_UNBROKEN = 0x20;
/** The scan gave a break before this segment in text that also has unbroken boundaries. */
export const FLAG_RETURNABLE = 0x40;

export const SEGMENT_KINDS: readonly SegmentBreakKind[] = [
  'text',
  'space',
  'zero-width-break',
  'soft-hyphen',
  'preserved-space',
  'tab',
  'zero-width-glue',
  'control',
  'hard-break',
];

export interface PreparedTextWithSegments {
  readonly segments: readonly string[];
  readonly kinds: readonly SegmentBreakKind[];
  readonly widths: ArrayLike<number>;
  /** @internal */
  readonly _segmentFlags: Uint8Array;
  /** @internal */
  readonly _simpleLineWalkFastPath: boolean;
  /** @internal */
  readonly _breakableFitAdvances: (number[] | null)[];
  /** @internal */
  readonly _breakableLineStartExtras: ((number[] | null)[] | null);
  /** @internal */
  readonly _discretionaryHyphenWidth: number;
  /** @internal */
  readonly _discretionaryHyphenContexts: number[] | null;
  /** @internal */
  readonly _lineEndTrims: number[] | null;
  /** @internal */
  readonly _tabStopAdvance: number;
  /** @internal */
  readonly _minimumTabAdvance: number;
}
