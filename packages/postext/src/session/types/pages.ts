// Pages and their designs: running elements, sections, parts and plates.
import type { Point, Rect, Block, Color, SourceRange } from './primitives.js';
import type { Line } from './lines.js';
import type { Image, Fragment } from './fragments.js';
import type { ComposedPage } from './composed.js';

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
