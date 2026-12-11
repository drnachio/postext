// The diagram model (#1958): what every input language (Mermaid first)
// parses into and every painter draws from. Graph types (flowchart, state,
// class, ER) share one graph; a sequence diagram and the data charts have
// models of their own.

/** The kinds of diagram Postext draws. */
export type DiagramKind = 'flowchart' | 'sequence' | 'state' | 'class' | 'er' | 'pie' | 'xychart' | 'quadrant';

/** Which way the ranks of a graph run. */
export type GraphDirection = 'TB' | 'BT' | 'LR' | 'RL';

/** The outline a node is drawn with. */
export type NodeShape =
  | 'rect' | 'round' | 'stadium' | 'subroutine' | 'cylinder' | 'circle' | 'doubleCircle'
  | 'diamond' | 'hexagon' | 'parallelogram' | 'parallelogramAlt' | 'trapezoid' | 'trapezoidAlt'
  | 'asymmetric' | 'document' | 'note'
  /** State diagrams: the start dot, the end bullseye, a fork/join bar. */
  | 'start' | 'end' | 'bar'
  /** Class and ER boxes: a title over compartments of rows. */
  | 'compartments';

/** What an edge ends in. Crow's-foot ends are ER cardinalities. */
export type EdgeEnd =
  | 'none' | 'arrow' | 'openArrow' | 'triangle' | 'circle' | 'cross' | 'diamond' | 'openDiamond'
  | 'one' | 'zeroOne' | 'many' | 'oneMany' | 'zeroMany';

export type EdgeLine = 'solid' | 'dotted' | 'thick' | 'invisible';

/** An inline colour or stroke written in the source (`style`,
 *  `classDef`, `linkStyle`): honoured only under `sourceStyles: 'honour'`
 *  (or when it names a class the config declares). */
export interface SourceStyle {
  fill?: string;
  stroke?: string;
  strokeWidth?: number;
  color?: string;
  dash?: boolean;
  fontWeight?: string;
}

/** A compartment row of a class or ER box. */
export interface CompartmentRow {
  text: string;
  /** ER: the attribute's type, name, keys and comment as columns. */
  cells?: string[];
  italic?: boolean;
  underline?: boolean;
}

export interface GraphNode {
  id: string;
  /** The label, lines split at `<br>` or `\n`. Empty for start/end dots. */
  label: string;
  shape: NodeShape;
  /** Class names the node carries (`:::name`, `class A name`). */
  classes: string[];
  /** Inline styles from `style A …` and the classes' `classDef`s. */
  style?: SourceStyle;
  /** Compartments (class and ER boxes): title stays in `label`. */
  compartments?: CompartmentRow[][];
  /** A stereotype shown above the title (`<<interface>>`). */
  annotation?: string;
  /** An icon id (`A@{ icon: "db" }`), drawn as a badge. */
  icon?: string;
  /** A link the node carries (`click A href "…"`). */
  link?: string;
  /** A tooltip (`click A "…" "tooltip"`). */
  tooltip?: string;
  /** The group the node belongs to, innermost. */
  group?: string;
  /** Order of appearance in the source. */
  order: number;
}

export interface GraphEdge {
  from: string;
  to: string;
  label?: string;
  line: EdgeLine;
  start: EdgeEnd;
  end: EdgeEnd;
  /** Ranks the edge spans at least (`--->` is 2). */
  minLen: number;
  /** Labels at the ends (class multiplicities: `"1" --> "*"`). */
  startLabel?: string;
  endLabel?: string;
  classes: string[];
  style?: SourceStyle;
  order: number;
}

/** A subgraph, a composite state, a namespace. */
export interface GraphGroup {
  id: string;
  label: string;
  parent?: string;
  direction?: GraphDirection;
  classes: string[];
  style?: SourceStyle;
}

/** A note pinned beside a node (state and class diagrams). */
export interface GraphNote {
  text: string;
  target: string;
  side: 'left' | 'right' | 'top' | 'bottom';
}

export interface GraphModel {
  kind: 'flowchart' | 'state' | 'class' | 'er';
  direction: GraphDirection;
  nodes: GraphNode[];
  edges: GraphEdge[];
  groups: GraphGroup[];
  notes: GraphNote[];
}

// ------------------------------------------------------------- sequence

export type SequenceArrow = 'solid' | 'dotted';
export type SequenceHead = 'none' | 'arrow' | 'open' | 'cross' | 'async';

export interface SequenceParticipant {
  id: string;
  label: string;
  actor: boolean;
  /** A box grouping participants (`box Aqua Team … end`). */
  box?: number;
  classes: string[];
}

export type SequenceEvent =
  | { type: 'message'; from: string; to: string; text: string; line: SequenceArrow; head: SequenceHead; activate?: boolean; deactivate?: boolean; number?: number }
  | { type: 'note'; over: string[]; side: 'left' | 'right' | 'over'; text: string }
  | { type: 'activate'; id: string }
  | { type: 'deactivate'; id: string }
  | { type: 'open'; kind: 'loop' | 'alt' | 'opt' | 'par' | 'critical' | 'break' | 'rect'; text: string; color?: string }
  | { type: 'else'; kind: 'else' | 'and' | 'option'; text: string }
  | { type: 'close' };

export interface SequenceModel {
  kind: 'sequence';
  participants: SequenceParticipant[];
  events: SequenceEvent[];
  boxes: Array<{ label: string; color?: string }>;
  autonumber: boolean;
}

// --------------------------------------------------------------- charts

export interface PieModel {
  kind: 'pie';
  title?: string;
  showData: boolean;
  slices: Array<{ label: string; value: number }>;
}

export interface XyChartModel {
  kind: 'xychart';
  title?: string;
  horizontal: boolean;
  xTitle?: string;
  /** Categories, or a numeric range when the axis is numeric. */
  categories?: string[];
  xRange?: [number, number];
  yTitle?: string;
  yRange?: [number, number];
  series: Array<{ type: 'bar' | 'line'; label?: string; values: number[] }>;
}

export interface QuadrantModel {
  kind: 'quadrant';
  title?: string;
  xLow?: string;
  xHigh?: string;
  yLow?: string;
  yHigh?: string;
  quadrants: [string?, string?, string?, string?];
  points: Array<{ label: string; x: number; y: number; classes: string[] }>;
}

export type DiagramModel = GraphModel | SequenceModel | PieModel | XyChartModel | QuadrantModel;

/** Class definitions the source wrote (`classDef name fill:…`). */
export type SourceClassDefs = Record<string, SourceStyle>;

/** A diagram read from its source: the model, the accessibility title and
 *  description the source gave, its own styles, and what could not be read. */
export interface ParsedDiagram {
  model: DiagramModel;
  accTitle?: string;
  accDescr?: string;
  /** The title (`---\ntitle: …\n---` front matter, `title` in charts). */
  title?: string;
  classDefs: SourceClassDefs;
  /** `%%{init: { "theme": … }}%%`. */
  init?: { theme?: string; themeVariables?: Record<string, string> };
  /** Lines the parser skipped, 1-based, with why. */
  skipped: Array<{ line: number; text: string }>;
}
