import type { ColorValue, Dimension } from '../page.js';

/** The kinds of diagram `diagrams.types` styles one by one (#1958). */
export type DiagramTypeName = 'flowchart' | 'sequence' | 'state' | 'class' | 'er' | 'pie' | 'xychart' | 'quadrant'
  | 'gantt' | 'timeline' | 'mindmap' | 'gitgraph' | 'journey';

/** The languages a diagram may be written in (#1969). */
export type DiagramInput = 'mermaid' | 'dot' | 'd2' | 'plantuml';

/** A fill that may be left out: a colour, or `'none'`. */
export type DiagramFill = ColorValue | 'none';

/** The words of a diagram (#1958). */
export interface DiagramFontConfig {
  /** Font family. `'body'` (the default of the book themes) is the body
   *  text's, `'mono'` the code listings'; any other name is a family of the
   *  book's fonts or a system stack. */
  family?: string;
  /** Size of node labels. A length, or `em` of the body text. */
  size?: Dimension;
  /** Size of edge labels, notes and axis labels. `em` of {@link size}. */
  labelSize?: Dimension;
  /** Size of the diagram's own title and group titles. `em` of {@link size}. */
  titleSize?: Dimension;
  /** Weight of node labels. */
  weight?: number;
  /** Weight of titles (groups, class and entity names, sequence actors). */
  titleWeight?: number;
}

/** How nodes are drawn. */
export interface DiagramNodeConfig {
  fill?: DiagramFill;
  stroke?: ColorValue;
  strokeWidth?: Dimension;
  /** Corner radius of rounded boxes (`(…)`) and of plain boxes too when
   *  above zero. `em` of the label size. */
  radius?: Dimension;
  /** Room between a node's outline and its label, across and down. */
  paddingX?: Dimension;
  paddingY?: Dimension;
  /** Widest a label runs before it wraps. */
  maxWidth?: Dimension;
  textColor?: ColorValue;
  /** A soft offset shadow under each node. */
  shadow?: boolean;
  /** Dashed outlines. */
  dash?: boolean;
}

/** How edges (arrows, messages, relations) are drawn. */
export interface DiagramEdgeConfig {
  color?: ColorValue;
  width?: Dimension;
  /** `'orthogonal'` runs in horizontal and vertical legs with rounded
   *  corners, `'spline'` in smooth curves (Mermaid's look), `'straight'`
   *  in straight legs through each rank. */
  routing?: 'orthogonal' | 'spline' | 'straight';
  cornerRadius?: Dimension;
  /** The head an arrow ends in: a filled triangle, an open one, two
   *  strokes. */
  arrowHead?: 'filled' | 'open' | 'line';
  /** Length of arrowheads and other ends. */
  capSize?: Dimension;
  /** Behind edge labels, so the line does not run through the words. */
  labelBackground?: DiagramFill;
  textColor?: ColorValue;
}

/** How groups (subgraphs, composite states, namespaces, sequence
 *  fragments) are drawn. */
export interface DiagramGroupConfig {
  fill?: DiagramFill;
  stroke?: ColorValue;
  strokeWidth?: Dimension;
  textColor?: ColorValue;
  padding?: Dimension;
  radius?: Dimension;
  dash?: boolean;
  titleAlign?: 'left' | 'center';
}

/** How notes are drawn. */
export interface DiagramNoteConfig {
  fill?: DiagramFill;
  stroke?: ColorValue;
  textColor?: ColorValue;
}

/** Room between nodes in a rank and between ranks. */
export interface DiagramSpacingConfig {
  node?: Dimension;
  rank?: Dimension;
}

/** One layer of diagram styling: the book's, a theme's, a type's. Each key
 *  left out keeps the layer below. */
export interface DiagramStyleLayer {
  font?: DiagramFontConfig;
  node?: DiagramNodeConfig;
  edge?: DiagramEdgeConfig;
  group?: DiagramGroupConfig;
  note?: DiagramNoteConfig;
  spacing?: DiagramSpacingConfig;
  /** Colour of the words not set by another key (titles, axes). */
  textColor?: ColorValue;
  /** A ground drawn behind the whole diagram. Default `'none'`. */
  background?: DiagramFill;
  /** Series and slice colours of charts, in order (#1958). */
  palette?: ColorValue[];
}

/** A semantic class (#1958): what a Mermaid `classDef` name, a `:::name`
 *  or `class A name` gives its nodes and edges. The look lives here, not
 *  in the source. */
export interface DiagramClassConfig {
  id: string;
  name?: string;
  node?: Pick<DiagramNodeConfig, 'fill' | 'stroke' | 'strokeWidth' | 'textColor' | 'dash'> & { fontWeight?: number };
  edge?: Pick<DiagramEdgeConfig, 'color' | 'width'> & { dash?: boolean };
}

/** A named diagram look (`PostextConfig.diagramThemes`), picked by
 *  `diagrams.theme` or a fence's `theme=…`. */
export interface DiagramThemeConfig extends DiagramStyleLayer {
  id: string;
  name?: string;
  /** The theme it starts from: a built-in (`book`, `classic`, `ink`,
   *  `blueprint`, `sketch`, `mermaid-default` …) or another theme. Default
   *  `book`. */
  extends?: string;
  /** Hand-drawn strokes. */
  sketch?: boolean;
  /** A grid drawn on the background, this far apart. */
  grid?: { color?: ColorValue; step?: Dimension };
  classes?: DiagramClassConfig[];
  types?: Partial<Record<DiagramTypeName, DiagramStyleLayer>>;
  /** What colours written in the source do (see `DiagramsConfig`). */
  sourceStyles?: 'classes' | 'ignore' | 'honour';
}

/** Diagrams and charts written as code (#1958): ```` ```mermaid ```` fences
 *  and `kind: 'diagram'` resources, drawn by Postext in the book's fonts
 *  and styled here. Every key left out keeps the theme's. */
export interface DiagramsConfig extends DiagramStyleLayer {
  /** Read ```` ```mermaid ```` fences as diagrams. Default `true`; off, they
   *  are code listings. */
  enabled?: boolean;
  /** The languages whose fences are read as diagrams (#1969): `mermaid`,
   *  `dot` (```` ```dot ```` and ```` ```graphviz ````), `d2`, `plantuml`
   *  (```` ```plantuml ```` and ```` ```puml ````). Default all four; a
   *  language left out prints its fences as code listings. */
  inputs?: DiagramInput[];
  /** The look: a built-in theme or the id of a `diagramThemes` entry.
   *  Default `'book'`. */
  theme?: string;
  /** Resource type of a captioned diagram fence (numbered with it). Default
   *  `'figure'`. */
  resourceType?: string;
  /** `'column'`: a diagram wider than its column is scaled down to it;
   *  `'natural'`: it keeps the size its fonts give it (and may stand out). */
  fit?: 'column' | 'natural';
  /** Smallest scale a diagram is set at before a `diagram` warning (`scaled`) reports it. */
  minScale?: number;
  /** Where a diagram narrower than its column stands. Default `'center'`. */
  align?: 'left' | 'center' | 'right';
  classes?: DiagramClassConfig[];
  types?: Partial<Record<DiagramTypeName, DiagramStyleLayer>>;
  /** Colours written in the source (`style`, `classDef` colours,
   *  `%%{init}%%` theme variables): `'classes'` (default) keeps the class
   *  names and takes their look from `classes`, dropping raw colours with
   *  a `diagram` warning (`styleIgnored`); `'ignore'` drops them quietly;
   *  `'honour'` draws them as written. */
  sourceStyles?: 'classes' | 'ignore' | 'honour';
  /** Print limits: strokes and words smaller than these (after scaling)
   *  are reported (`diagram` warnings `hairline` and `textTooSmall`).
   *  `thickenStrokes` (default `true`, #2429): a diagram scaled down to
   *  its column draws a stroke that would fall under `minStrokeWidth` at
   *  that width as thick as `minStrokeWidth`, so it prints; `false` keeps
   *  the theme's strokes and reports them. */
  print?: { minStrokeWidth?: Dimension; minTextSize?: Dimension; thickenStrokes?: boolean };
  /** Show sequence diagrams one message at a time in the HTML output, with
   *  buttons to step through (#1971). Default `false`; a fence's
   *  `reveal=steps` or `reveal=none` decides for one diagram. Print, PDF
   *  and EPUB show the whole diagram. */
  stepReveal?: boolean;
}

/** `diagrams` with its defaults filled in. Style layers stay as written:
 *  they are laid over the theme when a diagram is drawn. */
export interface ResolvedDiagramsConfig {
  enabled: boolean;
  inputs: DiagramInput[];
  theme: string;
  resourceType: string;
  fit: 'column' | 'natural';
  minScale: number;
  align: 'left' | 'center' | 'right';
  sourceStyles?: 'classes' | 'ignore' | 'honour';
  print: { minStrokeWidth: Dimension; minTextSize: Dimension; thickenStrokes: boolean };
  stepReveal: boolean;
  /** The book's own style layer (`font`, `node` … as written). */
  layer: DiagramStyleLayer;
  classes: DiagramClassConfig[];
  types: Partial<Record<DiagramTypeName, DiagramStyleLayer>>;
  /** `diagramThemes`. */
  themes: DiagramThemeConfig[];
}
