/**
 * The viewer's options, events and handle (#1764).
 */
import type { RenderPageOptions, TextGeometryOptions, TextRange, TextRect, VDTDocument, VDTPage } from 'postext';
import type { Annotation, AnnotationKind, AnnotationLayoutOptions } from 'postext/annotate';

/** How large the pages are shown: CSS px per page px, or fitted to the
 *  viewer's width or to a whole page in view. */
export type ViewerZoom = number | 'fit-width' | 'fit-page';

/** What a layer is told when it paints or mounts on a page. */
export interface LayerPageInfo {
  pageIndex: number;
  page: VDTPage;
  document: VDTDocument;
  /** CSS px per page px. */
  zoom: number;
}

/**
 * A host's own layer over the pages. `paint` draws on a canvas whose
 * coordinates are the page's (sheet px, as `rangeRects` and `caretAt`
 * give them), above the annotation marks. `mount` gets an element laid
 * over the page, scaled so that its CSS px are page px, for DOM the host
 * owns (comment pins, avatars, buttons); what it returns is called when
 * the page leaves the painted window or the layer is removed.
 */
export interface ViewerLayer {
  id: string;
  paint?(ctx: CanvasRenderingContext2D, info: LayerPageInfo): void;
  mount?(element: HTMLElement, info: LayerPageInfo): void | (() => void);
}

/** The strings the viewer shows or announces, for the host's language.
 *  `{n}`, `{count}` and `{text}` are filled in. */
export interface ViewerLabels {
  /** The viewer's accessible name. */
  viewer: string;
  /** A page's accessible name. */
  page: string;
  /** Announced when text is selected. */
  selection: string;
  /** Announced when the selection is cleared. */
  selectionCleared: string;
  /** An annotation's accessible name. */
  annotation: string;
  /** The kinds' names, used in `annotation`'s `{kind}`. */
  kinds: Record<AnnotationKind, string>;
}

export interface ViewerOptions {
  /** The laid-out document (`buildDocument`, or a worker's result). */
  document: VDTDocument;
  /** The Markdown the document was laid out from: words for a double
   *  click, the selected text and what a copy puts on the clipboard. */
  markdown?: string;
  /** Marks to show over the text (`postext/annotate`). */
  annotations?: readonly Annotation[];
  /** Default `'fit-width'`. */
  zoom?: ViewerZoom;
  /** Bounds of a numeric zoom. Defaults 0.1 and 8. */
  minZoom?: number;
  maxZoom?: number;
  /** CSS px between pages and round them. Default 16. */
  gap?: number;
  /** Show each page as trimmed, without bleed, slug and crop marks.
   *  Coordinates stay the sheet's. Default false. */
  trim?: boolean;
  /** Whether a drag selects text. Default true. */
  selectable?: boolean;
  /** Pages painted beyond those in view, each side. Default 2. */
  overscan?: number;
  /** Passed to `renderPageToCanvas` (its `scale` and `trim` are the
   *  viewer's). */
  render?: Omit<RenderPageOptions, 'scale' | 'trim'>;
  /** Which chapter of a carried page is this document's own. */
  geometry?: Pick<TextGeometryOptions, 'ownChapter'>;
  /** How the marks are laid out (font, note side, paper). */
  marks?: Omit<AnnotationLayoutOptions, 'ownChapter' | 'pages'>;
  /** Host layers, bottom to top. */
  layers?: readonly ViewerLayer[];
  labels?: Partial<Omit<ViewerLabels, 'kinds'>> & { kinds?: Partial<Record<AnnotationKind, string>> };
  /** What a copy puts on the clipboard. Default: the Markdown of the
   *  selection. */
  copyText?: (range: TextRange, markdown: string) => string;
  /** Paints a page; default `renderPageToCanvas`. */
  paintPage?: (page: VDTPage, doc: VDTDocument, canvas: HTMLCanvasElement, options: RenderPageOptions) => void;
}

/** A point of a page under the pointer, and what is there. */
export interface ViewerPointerEvent {
  pageIndex: number;
  /** Sheet px. */
  x: number;
  y: number;
  /** The Markdown offset nearest the point, when there is text. */
  offset?: number;
  /** The chapter the offset counts in, on a carried page. */
  chapter?: number;
  blockId?: string;
  /** Ids of the marks under the point, the top one first. */
  annotations: string[];
  originalEvent: MouseEvent | PointerEvent;
}

export interface ViewerSelectionEvent {
  /** Null when cleared. */
  range: TextRange | null;
  /** The Markdown in the range, when the viewer has it. */
  text: string;
  rects: TextRect[];
}

export interface ViewerEvents {
  /** The selection changed, while dragging too. */
  selectionchange: ViewerSelectionEvent;
  /** A selection was made: the pointer was released, a word double
   *  clicked or the keyboard extended it. */
  select: ViewerSelectionEvent;
  click: ViewerPointerEvent;
  /** The pointer moved onto other marks or another block. */
  hover: ViewerPointerEvent;
  /** A mark was pressed, by pointer or keyboard. */
  annotationclick: { id: string; annotation: Annotation; pageIndex: number; originalEvent: Event };
  /** The page most in view changed. */
  pagechange: { pageIndex: number };
  zoomchange: { zoom: number };
  /** A page was painted. */
  render: { pageIndex: number };
}

export interface RevealOptions {
  behavior?: ScrollBehavior;
}

/** The viewer `createViewer` returns. */
export interface PostextViewer {
  /** The element the viewer made inside the container. */
  readonly element: HTMLElement;
  readonly document: VDTDocument;
  readonly markdown: string | undefined;
  /** CSS px per page px. */
  readonly zoom: number;
  /** The page most in view. */
  readonly pageIndex: number;
  readonly selection: TextRange | null;
  setDocument(document: VDTDocument, markdown?: string): void;
  setMarkdown(markdown: string | undefined): void;
  setAnnotations(annotations: readonly Annotation[]): void;
  readonly annotations: readonly Annotation[];
  setZoom(zoom: ViewerZoom): void;
  goToPage(pageIndex: number, options?: RevealOptions): void;
  /** Scroll a range of the Markdown into view. False when it is on no page. */
  revealRange(range: TextRange, options?: RevealOptions): boolean;
  revealAnnotation(id: string, options?: RevealOptions): boolean;
  setSelection(range: TextRange | null): void;
  addLayer(layer: ViewerLayer): () => void;
  removeLayer(id: string): void;
  /** Repaint the host layers (after the host's own data changed). */
  refreshLayers(): void;
  /** The range on the pages, as `rangeRects` gives it. */
  rangeRects(range: TextRange): TextRect[];
  /** A page point (sheet px) in viewport px. */
  pageToClient(pageIndex: number, x: number, y: number): { x: number; y: number } | null;
  /** A viewport point on a page, in sheet px; null off the pages. */
  clientToPage(clientX: number, clientY: number): { pageIndex: number; x: number; y: number } | null;
  /** The element of a page (its box, for the host to position things). */
  pageElement(pageIndex: number): HTMLElement | null;
  on<K extends keyof ViewerEvents>(type: K, handler: (event: ViewerEvents[K]) => void): () => void;
  destroy(): void;
}
