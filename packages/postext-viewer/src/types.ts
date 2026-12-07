/**
 * The viewer's options, events and handle (#1764).
 */
import type { CaretAffinity, CaretLine, LayoutAheadPaint, RenderPageOptions, TextGeometryOptions, TextRange, TextRect, VDTDocument, VDTPage } from 'postext';
import type { Annotation, AnnotationKind, AnnotationLayoutOptions } from 'postext/annotate';
import type { ViewerEditEvents, ViewerEditing, ViewerEditOptions } from './edit/types.js';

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
  /** Sheet px cut from each side of the page as it is shown (`trim`),
   *  else 0: a sheet point (x, y) stands at ((x − inset) × zoom,
   *  (y − inset) × zoom) from the corner of the page's box on screen. */
  inset: number;
  /** Counts the contents this page's box has shown: it grows when a new
   *  layout (`setDocument`) changed the page, and stands while the page
   *  is kept. A layer that caches what it drew for a page keys it by
   *  this. */
  revision: number;
}

/**
 * A host's own layer over the pages. `paint` draws on a canvas whose
 * coordinates are the page's (sheet px, as `rangeRects` and `caretAt`
 * give them), above the annotation marks. `mount` gets an element laid
 * over the page, scaled so that its CSS px are page px, for DOM the host
 * owns (comment pins, avatars, buttons); what it returns is called when
 * the page leaves the painted window or the layer is removed.
 *
 * After a new layout (`setDocument`) both run again on the pages that
 * changed. A page that was kept is not mounted again, and is painted
 * again only when its marks or the selection on it changed.
 *
 * A layer with `update` is mounted once per page: where the viewer would
 * mount it again (a page that changed, new marks or Markdown,
 * `refreshLayers`) it calls `update` with the same element, and also
 * when the zoom changes. What the layer built there keeps its state and
 * the keyboard focus. A layer without `update` is mounted again in a new
 * element in those cases, as before 0.3, and is not told of a zoom.
 * Adding or removing a layer leaves the mounts of the others alone.
 */
export interface ViewerLayer {
  id: string;
  paint?(ctx: CanvasRenderingContext2D, info: LayerPageInfo): void;
  mount?(element: HTMLElement, info: LayerPageInfo): void | (() => void);
  /** The page under a mount changed, its marks did, or the zoom: bring
   *  what `mount` built up to date, in the same element. */
  update?(element: HTMLElement, info: LayerPageInfo): void;
  /**
   * What a CSS px is inside the mount. `'page'` (the default): a sheet
   * px, the mount scaled with the zoom, so things are placed with the
   * numbers `rangeRects` gives and grow with the page. `'screen'`: a
   * screen px; the mount is the page's box as it is shown and nothing in
   * it is scaled, for marks of a fixed size and interface written in
   * screen px (place them with `info.zoom` and `info.inset`). Every mount
   * has the custom property `--pv-zoom`, kept up to date.
   */
  space?: 'page' | 'screen';
  /**
   * Whose a press inside this layer's mount is. A press, a click, a
   * double click or a move over what the layer mounted is the layer's:
   * the viewer starts no selection, places no caret and emits no event
   * of its own for it (#1796). True hands those to the viewer as well,
   * for marks that only decorate the text under them. Default false.
   */
  passPointer?: boolean;
}

/** The strings the viewer shows or announces, for the host's language.
 *  `{n}`, `{count}` and `{text}` are filled in. */
export interface ViewerLabels {
  /** The viewer's accessible name. */
  viewer: string;
  /** A page's accessible name: `{n}` is its place in the document,
   *  `{count}` the number of pages and `{label}` the label printed on it
   *  (`page.pageLabel`: "iv", "12"). Or a function of the page. */
  page: string | ((page: VDTPage, index: number, count: number) => string);
  /** Announced when text is selected. */
  selection: string;
  /** Announced when the selection is cleared. */
  selectionCleared: string;
  /** An annotation's accessible name. */
  annotation: string;
  /** Announced when the caret comes to another line: `{text}` is the
   *  line. Default `'{text}'`. */
  caretLine?: string;
  /** The name of the surface that takes the text (`editable`). */
  input?: string;
  /** The kinds' names, used in `annotation`'s `{kind}`. */
  kinds: Record<AnnotationKind, string>;
}

export interface ViewerOptions extends ViewerEditOptions {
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
  /**
   * How the pages stand (#1793). `'none'` (the default): a column, one
   * page under another. `'facing'`: the book's openings, the two facing
   * pages side by side with no space at the spine. The first page stands
   * alone on its side as the book is bound (`document.binding`: in a
   * book bound on its right edge the recto is the left page), and where
   * the document starts (`document.pageIndexOffset`); a last page
   * without a partner stands alone too. `'fit-width'` and `'fit-page'`
   * fit an opening; Page Up and Page Down go by openings. Each page's
   * element carries `data-side` (`left` or `right`). With `trim` the
   * trimmed pages meet at the spine; without, the whole sheets do.
   */
  spread?: 'none' | 'facing';
  /** Whether a drag selects text. Default true. */
  selectable?: boolean;
  /**
   * A caret on the page (#1790). Default false: the viewer is a reader's,
   * as before 0.3. With it a click places the caret, Shift + click and a
   * drag extend the selection from it, a double click selects a word and
   * a triple click a paragraph (a drag after either goes on by words or
   * by paragraphs), and the keys move it as the platform's text fields
   * do: the arrows, with Option or Ctrl by words and paragraphs, Command
   * + arrow or Home and End to the edges of the line, Page Up and Page
   * Down by a view, each with Shift extending the selection, Select all,
   * and Escape collapsing the selection to the caret. The viewer scrolls
   * by the least that keeps the caret's line in view. Needs `markdown`,
   * and has no effect with `selectable: false`.
   */
  caret?: boolean;
  /**
   * The host holds the selection (#1796). The viewer shows the one it is
   * given (`setSelection`, `setCaret`, `setDocument`) and never changes it
   * itself: what the person asks for with the pointer or the keys arrives
   * as `selectionrequest`, and nothing is selected until the host answers
   * with `setSelection`. Default false: the viewer applies each request
   * unless a listener of `selectionrequest` calls `preventDefault()`.
   */
  controlledSelection?: boolean;
  /** How far, in CSS px, the pointer may be released from where it was
   *  pressed for the press to count as a `click`. Default 4. */
  clickDistance?: number;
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
  /**
   * Attributes for a page's element, which the viewer keeps on it across
   * documents: it asks again for every page at each new document and
   * writes what differs. `class` holds class names, added beside the
   * viewer's own. A value of `null`, `undefined` or `false` leaves the
   * attribute out; `true` sets it empty. The viewer's own (`data-page`,
   * `data-cut`, `data-side`, `role`, `aria-label`, `style`) are not taken
   * from here.
   */
  pageAttributes?: (page: VDTPage, index: number) => Record<string, string | number | boolean | null | undefined> | null | undefined;
  /** The viewer's element is a named `region`. Default true. False leaves
   *  it without a role and a name, for a host that puts the viewer inside
   *  a landmark of its own. */
  landmark?: boolean;
  /** The viewer's element is a stop of the Tab key. Default true. False
   *  leaves it out of the tab order: a press still gives it the focus,
   *  and the marks of the pages stay stops. */
  focusable?: boolean;
  /** Ctrl or Cmd with +, − and = zoom the pages while the viewer has the
   *  focus. Default true. False leaves those keys to the page. */
  zoomKeys?: boolean;
  /** Ctrl or Cmd with the wheel (a pinch on a trackpad) zooms the pages
   *  about the pointer. Default false: the gesture is the page's. */
  zoomWheel?: boolean;
  /** Add the viewer's stylesheet to the document as a `<style>` element.
   *  Default true. False for a host that loads `postext-viewer/styles.css`
   *  (or adds `viewerStyles`) itself. Read when the viewer is made. */
  injectStyles?: boolean;
  /** The `nonce` of the `<style>` element the viewer adds, for a page
   *  whose style policy asks for one. Read when the viewer is made. */
  nonce?: string;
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
  /**
   * The offset of the place in text nearest the point on its page, for a
   * point off the text too (a margin, the gap between two paragraphs, a
   * picture): where a caret put there would stand (`caretNear` of
   * `postext`). Absent on a page without text of this document. Worked
   * out when it is read.
   */
  readonly nearestOffset?: number;
  /** The side of `nearestOffset` the point is on, where a line wraps. */
  readonly nearestAffinity?: CaretAffinity;
  originalEvent: MouseEvent | PointerEvent;
}

/** An event the viewer acts on after its listeners ran, unless one of
 *  them refused it. */
export interface ViewerCancelable {
  /** Keep the viewer from doing what it would do next. */
  preventDefault(): void;
  readonly defaultPrevented: boolean;
}

/**
 * A press on a page (`pointerdown`), before the viewer acts on it.
 * `preventDefault()` makes the press the host's alone: the viewer starts
 * no selection, places no caret, and the click that ends it clears
 * nothing.
 */
export interface ViewerPressEvent extends ViewerPointerEvent, ViewerCancelable {
  /** 1 for a press, 2 for the second of a double click, 3 for the third
   *  of a triple click (within half a second and 5 CSS px of the last). */
  clicks: number;
}

/** A double click, before the viewer selects the word.
 *  `preventDefault()` leaves the selection as it is. */
export interface ViewerDoubleClickEvent extends ViewerPressEvent {
  /** The word there, when the viewer has the Markdown and there is one. */
  range: TextRange | null;
}

/** What changed a selection: the person's pointer, a key, or the host
 *  (`setSelection`, `setCaret`, `setDocument`). */
export type ViewerSource = 'pointer' | 'keyboard' | 'api';

export interface ViewerSelectionEvent {
  /** Null when nothing is selected. */
  range: TextRange | null;
  /** The Markdown in the range, when the viewer has it. */
  text: string;
  rects: TextRect[];
  /** Where the selection started and the end that moves: the range with
   *  its direction. The same offset when nothing is selected and the
   *  viewer holds a place (the last press, a caret); null when it holds
   *  none. */
  anchor: number | null;
  focus: number | null;
  source: ViewerSource;
  /** The page under the pointer, for a change the pointer made over a
   *  page. */
  pageIndex?: number;
}

/**
 * What the person asks the selection to become (`selectionrequest`),
 * before anything changes. In the default mode `preventDefault()` refuses
 * it; with `controlledSelection` the viewer changes nothing either way and
 * the host answers with `setSelection({ anchor, focus, affinity })`.
 */
export interface ViewerSelectionRequest extends ViewerCancelable {
  /** Null when the request is to hold no place at all (a click off the
   *  text in a viewer without a caret). */
  anchor: number | null;
  focus: number | null;
  affinity: CaretAffinity;
  /** The two in order; null when they are the same place. */
  range: TextRange | null;
  text: string;
  source: 'pointer' | 'keyboard';
  /** The gesture ended: the pointer was released, a word was double
   *  clicked, a key was pressed. False while a drag goes on. */
  final: boolean;
  pageIndex?: number;
  originalEvent?: Event;
}

/** A caret: where the selection started (`anchor`) and where it moves
 *  (`focus`), offsets in the Markdown; the same offset when nothing is
 *  selected. `affinity` is the side of the focus the caret stays with
 *  where a line wraps there (`CaretAffinity` of `postext`). */
export interface ViewerCaret {
  anchor: number;
  focus: number;
  affinity: CaretAffinity;
}

/** A caret as a host gives it: the anchor is the focus when absent, the
 *  affinity `'downstream'`. */
export interface CaretInput {
  anchor?: number;
  focus: number;
  affinity?: CaretAffinity;
}

export interface ViewerCaretEvent {
  /** Null when the viewer holds no place. */
  caret: ViewerCaret | null;
  source: ViewerSource;
  /** Where the caret is drawn (`caretRect` at its focus): a line across
   *  the text line, in sheet px. Null when it is on no page. */
  rect: CaretLine | null;
}

/**
 * The rest of a new state, given to `setDocument` with the document:
 * everything is applied in one pass and painted once, so no frame shows
 * the new pages with the old selection or the old marks.
 */
export interface SetDocumentOptions {
  /** The Markdown the document was laid out from. Absent: it stands. */
  markdown?: string;
  /** The selection, in the new Markdown: a range, or an anchor and a
   *  focus; null clears it. Absent: its offsets stand and it is placed
   *  again on the new pages. Fires `selectionchange` when it differs,
   *  never `select`. */
  selection?: TextRange | CaretInput | null;
  /** The marks. Absent: they stand, laid out again on the new pages. */
  annotations?: readonly Annotation[];
  /** The caret, in the new Markdown; it sets the selection too. Null
   *  takes the caret away. Absent: its offsets stand
   *  and it is placed again on the new pages. Fires `caretchange` when it
   *  differs. */
  caret?: CaretInput | number | null;
  /**
   * Where the view stands afterwards. `'keep'` (the default): the same
   * point of the same page under the same pixel; when pages were added or
   * removed before the view, the text that was at the top of the view
   * stays where it was (this needs the Markdown before and after).
   * `'page'`: the top of the page that was most in view, as before 0.3.
   * `'caret'`: as `'keep'`, then the least scroll that shows the caret's
   * line, when the new layout took it out of view.
   */
  reveal?: 'keep' | 'page' | 'caret';
  /**
   * Which pages keep their box, painting, marks and mounts.
   * `'equal'` (the default): a page that is the same object as the page
   * before it at its index (a worker build with `tapesKey` answers with
   * those), or whose content is equal to it apart from its places in the
   * source (a host that builds whole documents). `'same'`: the same
   * objects only, without comparing contents. `'none'`: every page is
   * painted again, for a host that changed what the painter reads from
   * outside the document (a registered picture, a font that arrived).
   */
  keep?: 'equal' | 'same' | 'none';
  /**
   * The areas that changed, for a document that differs from the one shown
   * in them alone (and in its places in the source): what `createLayoutAhead`
   * gives with a paragraph laid out ahead. The pages it names are painted
   * over in those areas, on the painting they have; the others stand, and
   * none is compared. Not with `keep: 'none'`.
   */
  paint?: readonly LayoutAheadPaint[];
}

/** What a `setDocument` did with the pages, by page index. */
export interface ViewerDocumentEvent {
  document: VDTDocument;
  /** Pages whose box, painting, marks and mounts stand. */
  kept: number[];
  /** Pages whose content changed. Those in the painted window are painted
   *  again in place (the ones in view within the call, the others in the
   *  next frames), each with a `render`; the rest when they come into it. */
  repainted: number[];
  /** Pages the document has past the count of the one before. */
  added: number[];
  /** Page indexes of the document before that this one does not reach. */
  removed: number[];
}

/** The options that can change on a live viewer (`setOptions`). */
export type ViewerLiveOptions = Partial<Pick<ViewerOptions,
  'selectable' | 'caret' | 'controlledSelection' | 'clickDistance' | 'render' | 'labels' | 'geometry' | 'marks'
  | 'trim' | 'gap' | 'overscan' | 'copyText' | 'paintPage' | 'minZoom' | 'maxZoom'
  | 'pageAttributes' | 'landmark' | 'focusable' | 'zoomKeys' | 'zoomWheel' | 'spread' | 'editable' | 'composition'>>;

/** A page's painting, or something of a layer's on a page, threw. */
export interface ViewerErrorEvent {
  pageIndex: number;
  error: unknown;
  /** The layer whose `paint`, `mount`, `update` or clean-up threw; absent
   *  when it was the page's own painting, or a function of the options
   *  asked about the page (`pageAttributes`, `labels.page`). */
  layer?: string;
}

/** How far the view is scrolled, in a way that holds at any zoom: the
 *  page the top of the view is on (or the first below it) and how far
 *  down that page it stands, as a fraction of the page's height. The
 *  fraction is below 0 in the space above the page. */
export interface ViewerScrollPosition {
  pageIndex: number;
  fraction: number;
}

export interface ViewerScrollEvent {
  /** The scroll of `scrollElement`, CSS px. */
  scrollTop: number;
  scrollLeft: number;
  position: ViewerScrollPosition;
  /** True when this scroll answers `scrollPosition` being set: a host
   *  that keeps two views at the same place passes on the others only. */
  set: boolean;
}

/** What changed the zoom: the zoom keys, the wheel (`zoomWheel`), a call
 *  (`setZoom`, `setOptions`, a new document under a fitted zoom) or the
 *  viewer's box changing size under a fitted zoom. */
export type ViewerZoomSource = 'keyboard' | 'wheel' | 'api' | 'resize';

export interface ViewerEvents extends ViewerEditEvents {
  /** The selection changed, while dragging too. */
  selectionchange: ViewerSelectionEvent;
  /** A selection was made: the pointer was released, a word double
   *  clicked or the keyboard extended it. */
  select: ViewerSelectionEvent;
  /** The anchor, the focus or the side of the focus changed: by the
   *  pointer, a key, `setCaret`, `setSelection` or a new document. */
  caretchange: ViewerCaretEvent;
  /** The person asks for another selection; nothing has changed yet. */
  selectionrequest: ViewerSelectionRequest;
  /** A press on a page, of any button, before the viewer acts on it. */
  pointerdown: ViewerPressEvent;
  /** A double click on a page, before the word is selected. With
   *  `caret: true` it comes at the second press, where the word is
   *  taken; without, at the second release. */
  dblclick: ViewerDoubleClickEvent;
  /** A press released within `clickDistance` of where it was made. */
  click: ViewerPointerEvent;
  /** The pointer moved onto other marks or another block. */
  hover: ViewerPointerEvent;
  /** A mark was pressed, by pointer or keyboard. */
  annotationclick: { id: string; annotation: Annotation; pageIndex: number; originalEvent: Event };
  /** The page most in view changed. */
  pagechange: { pageIndex: number };
  zoomchange: { zoom: number; source: ViewerZoomSource };
  /** The view was scrolled, by anything. */
  scroll: ViewerScrollEvent;
  /** A page was painted. */
  render: { pageIndex: number };
  /** A page's painting threw: the page is left blank (`repaint` tries
   *  again) and the others are painted. Or a layer threw on a page: the
   *  other layers and pages go on. */
  error: ViewerErrorEvent;
  /** A new document was set: what became of each page. Fired after the
   *  pages in view were painted. */
  documentchange: ViewerDocumentEvent;
}

export interface RevealOptions {
  behavior?: ScrollBehavior;
  /**
   * Where the place stands down the view. `'nearest'`: the least scroll
   * that shows it, none when it is in view. `'start'`: at the top.
   * `'center'`: in the middle. Without it, a third of the way down
   * whether or not it was in view, as before 0.3.
   */
  block?: 'nearest' | 'start' | 'center';
  /** The same across the view, for pages wider than it. Without it the
   *  view is not scrolled across, as before 0.3. */
  inline?: 'nearest' | 'start' | 'center';
}

/** The viewer `createViewer` returns. */
export interface PostextViewer extends ViewerEditing {
  /** The element the viewer made inside the container. */
  readonly element: HTMLElement;
  readonly document: VDTDocument;
  readonly markdown: string | undefined;
  /** CSS px per page px. */
  readonly zoom: number;
  /** The page most in view; of two facing pages, the first. */
  readonly pageIndex: number;
  /** How the pages stand: a column, or the book's openings
   *  (`setOptions({ spread })` changes it). */
  readonly spread: 'none' | 'facing';
  /** The selection, in order; null when nothing is selected. `caret`
   *  gives its direction. */
  readonly selection: TextRange | null;
  /** The selection's anchor and focus, the same offset when nothing is
   *  selected: the caret. With `caret: true` it is drawn and the keys
   *  move it; without, it is the place a Shift + press extends from.
   *  Null until a press, a key or the host places one. */
  readonly caret: ViewerCaret | null;
  /**
   * Show a new layout. Pages that did not change keep their box, their
   * painting, their marks and their host mounts; the others are painted
   * to a buffer and swapped in, so the old painting shows until the new
   * one is ready. The scroll keeps the same point of the same page under
   * the same pixel (see `SetDocumentOptions.reveal`). `documentchange`
   * says what was kept, repainted, added and removed.
   *
   * With an options object the Markdown, the selection and the marks of
   * the new state are applied in the same pass and painted once.
   *
   * The call of 0.2, `setDocument(document, markdown?)`, keeps working:
   * given the document the viewer already shows, it paints every page
   * again (for a font or a picture that arrived late).
   */
  setDocument(document: VDTDocument, options?: SetDocumentOptions): void;
  setDocument(document: VDTDocument, markdown?: string): void;
  setMarkdown(markdown: string | undefined): void;
  setAnnotations(annotations: readonly Annotation[]): void;
  readonly annotations: readonly Annotation[];
  setZoom(zoom: ViewerZoom): void;
  goToPage(pageIndex: number, options?: RevealOptions): void;
  /** Scroll a range of the Markdown into view: its first line. False
   *  when it is on no page. */
  revealRange(range: TextRange, options?: RevealOptions): boolean;
  revealAnnotation(id: string, options?: RevealOptions): boolean;
  /** Scroll a place of the Markdown into view: the line a caret at
   *  `offset` stands on (the nearest one for an offset outside the
   *  text). False when no page holds text. */
  revealOffset(offset: number, options?: RevealOptions & { affinity?: CaretAffinity }): boolean;
  /** The element that scrolls, for a host that reads or listens to it. */
  readonly scrollElement: HTMLElement;
  /**
   * How far the view is scrolled, as a page and a fraction of it: read
   * it from one viewer and set it on another of the same document, at any
   * zoom, and both show the same place at the top. Setting it scrolls at
   * once, and not at all when the view is already there.
   */
  scrollPosition: ViewerScrollPosition;
  /**
   * Select a range, or an anchor and a focus (the same offset for a
   * caret); null clears the selection and the caret stays at its focus.
   * For a range, `direction` says which end the focus is at: its end
   * (`'forward'`, the default) or its start. `silent` emits no event and
   * announces nothing, for a host that puts back a selection of its own.
   * `reveal` scrolls by the least that shows the focus.
   */
  setSelection(range: TextRange | CaretInput | null, options?: { direction?: 'forward' | 'backward'; silent?: boolean; reveal?: boolean }): void;
  /** Place the caret: an offset, or an anchor and a focus to select
   *  between them; null takes it away. The view scrolls by the least
   *  that shows it unless `reveal` is false. */
  setCaret(caret: CaretInput | number | null, options?: { reveal?: boolean; silent?: boolean }): void;
  /**
   * Change options on the live viewer. Only what a change needs is done
   * again: `render` and `paintPage` paint the pages again; `trim`, `gap`,
   * `minZoom` and `maxZoom` lay the pages out again and keep the place in
   * view; `geometry` and `marks` lay the marks and the selection out
   * again; `labels` renames what is announced; `selectable` and `caret`
   * take effect at the next press or key. An option given with the value
   * it has does nothing.
   */
  setOptions(options: ViewerLiveOptions): void;
  /** Paint a page again, or every page of the painted window: for a
   *  `paintPage` whose result changed, a picture or a font that arrived. */
  repaint(pageIndex?: number): void;
  addLayer(layer: ViewerLayer): () => void;
  removeLayer(id: string): void;
  /** The host's own data changed: paint the layers again, and call
   *  `update` on the mounts of the layers that have it (the others are
   *  mounted again, as before 0.3). */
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
