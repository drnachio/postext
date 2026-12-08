import type { BoundingBox, CaretLine, LayoutAheadPaint, TextRange, TextRect, VDTDocument, VDTPage } from 'postext';
import type { Annotation, AnnotationShape } from 'postext/annotate';
import type { PageBox, PagePlace, PageSize, TrackLayout } from './layout.js';
import type { PageDress } from './labels.js';
import type { ViewerCaret, ViewerEvents, ViewerLabels, ViewerLayer, ViewerOptions, ViewerZoom } from './types.js';

/** A page's elements; the canvases and the overlay only while the page
 *  is in the painted window. */
export interface PageView {
  element: HTMLElement;
  paint: HTMLCanvasElement | null;
  marks: HTMLCanvasElement | null;
  overlay: HTMLElement | null;
  /** Device px per page px the painting was made at; 0 when none. */
  paintedAt: number;
  /** The page the painting shows, or one that paints the same; null when
   *  there is none. Another page than the document's at this index: the
   *  painting is of the layout before and waits to be replaced. */
  painted: VDTPage | null;
  /** The areas in which the page differs from the one painted, when it
   *  differs in those alone (`SetDocumentOptions.paint`): the painting is
   *  made over in them, moves copied from the paintings before while
   *  those stand (#1848). Null: the page is painted whole. */
  areas: LayoutAheadPaint[] | null;
  /** Areas copied by whole pixels from a place a fraction of a pixel off
   *  (#1848), painted again once the frame of the key is on the screen. */
  refine: BoundingBox[] | null;
  /** The painting is the host's (`paintPage`, #1854): never made over by
   *  areas, and no move copies from it. */
  byHost: boolean;
  /** Counts the contents this box has shown (`LayerPageInfo.revision`). */
  revision: number;
  /** The box as last written to the element's style. */
  placed: PageBox | null;
  /** The host mounts, by layer id: the layer that made each, its
   *  element and its clean-up. */
  mounted: Map<string, { layer: ViewerLayer; host: HTMLElement; off: void | (() => void) }>;
  /** What the viewer last wrote on the element for the page: its name,
   *  its cut and the host's attributes and classes (`pageAttributes`). */
  name: string | null;
  cut: string | null;
  side: 'left' | 'right' | null;
  dress: PageDress;
}

export interface ViewerState {
  options: ViewerOptions;
  labels: ViewerLabels;
  doc: VDTDocument;
  markdown: string | undefined;
  annotations: readonly Annotation[];
  shapes: Map<number, AnnotationShape[]>;
  zoomMode: ViewerZoom;
  zoom: number;
  gap: number;
  inset: number;
  sizes: PageSize[];
  layout: TrackLayout;
  /** Each page's side and opening when the pages face each other
   *  (`spread: 'facing'`); null in a column. */
  places: PagePlace[] | null;
  views: PageView[];
  window: [number, number] | null;
  pageIndex: number;
  selection: TextRange | null;
  selectionRects: Map<number, TextRect[]>;
  /** The text a composition has put so far, underlined (`editable`). */
  composingRects: Map<number, TextRect[]>;
  /** The element that takes the text and holds the focus (`editable`). */
  input: HTMLElement | null;
  /** The selection's anchor and focus (the caret), the line it stands on
   *  and the goal position a run of moves across the lines keeps. */
  caret: ViewerCaret | null;
  caretLine: CaretLine | null;
  caretGoal: number | undefined;
  /** Set by the selection: called when a new document was shown. */
  caretSync: ((before: ViewerCaret | null, rangeBefore: TextRange | null, reveal: boolean) => void) | null;
  layers: ViewerLayer[];
  root: HTMLElement;
  scroller: HTMLElement;
  track: HTMLElement;
  live: HTMLElement;
  frame: number;
  /** The next scroll answers `scrollPosition` being set. */
  scrollSet: boolean;
  /** The selection's colour as last read from the styles, for one task. */
  selectionColor: string | null;
  destroyed: boolean;
  /** While `setDocument` paints the pages in view with moves (#1848): the
   *  paintings of the document before, by page, that the moves copy from
   *  (a page's own canvas, or a copy of it taken before it was painted
   *  over), and the canvases replaced, given up once the pass is done. */
  previous: Map<number, HTMLCanvasElement> | null;
  spent: HTMLCanvasElement[];
  /** The pages the moves of the pass copy from. */
  sources: Set<number> | null;
  /** Canvases off the page kept for those copies, from pass to pass. */
  spare: HTMLCanvasElement[];
  /** Asks for the areas to `refine` to be painted after the next frame. */
  refineSoon: () => void;
  emit<K extends keyof ViewerEvents>(type: K, event: ViewerEvents[K]): void;
}
