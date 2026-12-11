// What drawing a diagram gives back (#1958).
import type { ScoreSystem } from '../music/types.js';
import type { DiagramKind } from './model.js';

/** A problem met while reading or drawing a diagram. */
export interface DiagramWarning {
  kind:
    | 'diagramSyntaxError'
    | 'diagramTypeUnsupported'
    | 'diagramStyleIgnored'
    | 'diagramUnknownClass'
    | 'diagramUnknownTheme'
    | 'chartDataMissing';
  /** The class, theme or type named. */
  name?: string;
  /** 1-based line of the source. */
  line?: number;
  /** The source text the parser could not read. */
  text?: string;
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
}
