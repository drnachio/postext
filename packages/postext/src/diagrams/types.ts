// What drawing a diagram gives back (#1958).
import type { ScoreSystem } from '../music/types.js';
import type { DiagramKind } from './model.js';
import type { ResolvedDiagramsConfig } from '../types/resources/diagrams.js';
import type { DiagramBook } from './style.js';
import type { Measure } from './text.js';

export interface DiagramRenderOptions {
  diagrams: ResolvedDiagramsConfig;
  book: DiagramBook;
  /** A theme the fence or resource picks (`theme=…`). */
  theme?: string;
  /** The column the diagram is set in, px: charts are drawn at it. */
  width: number;
  /** The document's language, for numbers and made alt text. */
  lang?: string;
  measure?: Measure;
  /** Layout hints (#1972): graph nodes moved by hand, in em of the node
   *  labels, by node id. */
  nudge?: Readonly<Record<string, DiagramNudge>>;
}

/** A problem met while reading or drawing a diagram. */
export interface DiagramWarning {
  kind:
    | 'diagramSyntaxError'
    | 'diagramTypeUnsupported'
    | 'diagramStyleIgnored'
    | 'diagramUnknownClass'
    | 'diagramUnknownTheme'
    | 'chartDataMissing'
    /** A layout hint names a node the diagram no longer has (#1972). */
    | 'diagramStaleHint';
  /** The class, theme or type named. */
  name?: string;
  /** 1-based line of the source. */
  line?: number;
  /** The source text the parser could not read. */
  text?: string;
}

/** A node of a drawn graph diagram (#1971, #1972): its box in the
 *  drawing's own px (top-left, before any scale), its words, and the link
 *  and tooltip a `click` line gave it. */
export interface DiagramNodeBox {
  id: string;
  x: number;
  y: number;
  w: number;
  h: number;
  /** Its label, lines joined by a space. */
  label: string;
  /** Where it links (a safe URL or a `#fragment`). */
  link?: string;
  /** The words a pointer resting on it shows. */
  tooltip?: string;
  /** The window the link opens in (`_blank`), as the source wrote it. */
  target?: string;
}

/** A layout hint (#1972): how far a node is moved from where the layout
 *  put it, in em of the diagram's node labels (`DiagramRender.em`). */
export interface DiagramNudge {
  x: number;
  y: number;
}

export interface DiagramRender {
  /** The drawing, at the size its fonts give it, px. */
  drawing: ScoreSystem;
  kind?: DiagramKind;
  /** Alt text: the source's `accTitle`/`accDescr`, else made from the model. */
  alt: string;
  /** A longer description of the structure, for screen readers. */
  description?: string;
  warnings: DiagramWarning[];
  /** The source did not read as a diagram: the drawing is empty and the
   *  caller sets the source as a listing. */
  failed?: boolean;
  /** The smallest stroke and word the drawing holds, px at its own size
   *  (for the print limits). */
  minStroke: number;
  minText: number;
  /** Graph diagrams (#1971, #1972): every node as drawn. */
  nodes?: DiagramNodeBox[];
  /** Sequence diagrams (#1971): the steps (messages and notes) the SVG
   *  groups as `data-pt-step` (nested, so hiding one hides those after it). */
  steps?: number;
  /** The size of the node labels, px: the unit of the layout hints. */
  em?: number;
}
