// The resolved print documents back to a semantic book, in reading order.
//
// Pages are read as the tagged PDF reads them (postext-pdf
// `structureFlow.ts`): column by column, then the page's floats, each moved
// to where it is read — after the text block with the highest content
// index up to its own. On the way:
//   - fragments of a block split across columns or pages (continuations
//     carry the head's id plus `-cont-N`) are joined into one paragraph;
//   - consecutive list items become nested lists by `listDepth`;
//   - blocks sharing a callout's `containerId` go into one box, nested
//     boxes by `calloutPath`; other containers (`:::paragraphs`) only lend
//     their paragraphs a style class;
//   - headings take levels that never skip one;
//   - footnote paragraphs (`footnoteNote`) leave the flow and become the
//     notes of the content document that cites them;
//   - each printed page leaves a page-break marker where its text starts;
//   - a part (a divider page, or `partMarks` without one) opens a
//     document of its own and the chapter goes on in a new one.

import type { ExerciseData, ExerciseRecord, ResolvedConfig, VDTBlock, VDTComicPage, VDTDocument, VDTFrame, VDTLine, VDTLineSegment, VDTPage } from 'postext';
import { exerciseDataOf, canonicalLocaleTag, comicBalloonKind, labelPlainText, comicBalloonText, comicSpeakerName, composedPaintOrder, composedReadingOrder, dimensionToPx, framePageRect, isComicSpreadPartner, joinComicSpread, pickTableStyle, primaryFontFamily, featureFamilyParts, parseFontString } from 'postext';
import type {
  CalloutNode,
  ComicNode,
  ComposedNode,
  FileModel,
  FigureNode,
  HeadingEntry,
  HeadingNode,
  InlineItem,
  ListItemNode,
  ListNode,
  MathNode,
  ScoreNode,
  Node,
  NoteModel,
  ParagraphNode,
  QuoteNode,
  TableCellNode,
  TableNode,
  TocNode,
  TocRowNode,
  StanzaNode,
  CodeNode,
  CodeRun,
  VerseLineNode,
  VerseNode,
  WrapFloat,
} from './model.js';
import { figureLabelsOverlay } from './labels.js';
import { calloutIcon, calloutTitle } from './calloutHead.js';
import { CSS_PX_PER_PT, drawnBoxSvg } from './exercises.js';
import { appendLine, appendLines, fontPx, idOf, mathSvg, plainText, xmlText, type InlineContext, type TextSink } from './inline.js';
import { echoes, letters } from './echoes.js';
import { cellImageOf, cropOf, diagramLinksOf, plainCaption, typeCaption } from './figures.js';

/** Where an id landed: its content document and element id. */
export interface Loc {
  file: FileModel;
  id: string;
}

/** Everything the walk found, for the serializer and the navigation. */
export interface BookModel {
  files: FileModel[];
  headings: HeadingEntry[];
  anchors: Map<string, Loc>;
  resources: Map<string, Loc>;
  /** Printed pages by book page index, in the order their markers were
   *  set. */
  pages: Map<number, { loc: Loc; label: string }>;
  notes: Map<string, Loc>;
  /** Pictures the text places (figures, table-cell images, box icons). */
  images: Set<string>;
  /** Pictures painted in one colour (a box's tinted icon): their colours. */
  tints?: Map<string, Set<string>>;
  /** Whether a picture has a text alternative / lacks one. */
  altText: boolean;
  missingAlt: boolean;
  maths: boolean;
  /** Whether a `:::verse` poem was read. */
  verse: boolean;
  /** Whether a poem set line by line was read (#620). */
  stanzas?: boolean;
  /** Whether a line of verse carries its number (#621). */
  lineNumbers?: boolean;
  /** Whether a line holds a tab at its stop (#622). */
  tabs?: boolean;
  /** Whether a code listing was read (#624). */
  code?: boolean;
  /** Original heading levels clamped to keep an unbroken XHTML outline (#2083). */
  clampedHeadings?: Set<number>;
  /** Paragraph styles used inside callouts (`calloutStyleId\0paraStyleId`, #2101). */
  calloutParaStyles?: Set<string>;
  /** Whether a figure or a box text wraps round was read (#627). */
  wraps?: boolean;
  /** Whether a picture with its labels drawn over it was read (#955). */
  labelLayers?: boolean;
  /** Whether a composed page was read (#862), and the callout styles its
   *  frames are set in: the stylesheet styles a frame's block with them. */
  composed?: boolean;
  frameStyles?: Set<string>;
  /** The drop caps the paragraphs open with (#623), as `lines-sink`
   *  pairs: one rule each. */
  dropCaps?: Set<string>;
  /** The classes of emphasis marks other than the filled dot on the
   *  default side the text uses (`inline.ts` `dotsClasses`, #428). */
  dots: Set<string>;
  /** First entry of a back-of-book index, of a bibliography, and the
   *  contents a `:::toc` prints. */
  index?: Loc;
  bibliography?: Loc;
  contents?: Loc;
  /** The first list of each resource type the book prints (`:::toc{of}`,
   *  #1949), in the order printed: the landmarks and the navigation
   *  document name them (`loi`, `lot`). */
  lists: { type: string; loc: Loc; rows: TocRowNode[] }[];
}

/** The book language when a chapter does not set its own. */
export interface WalkOptions {
  language: string;
}

const fragmentKey = (block: VDTBlock): string => block.id.replace(/-cont-\d+$/, '');

const isTocRow = (block: VDTBlock): boolean => block.tocEntry !== undefined || block.tocPart !== undefined;

/** The source range of a block, as a key. */
const rangeKey = (block: VDTBlock): string => `${block.sourceStart ?? ''}:${block.sourceEnd ?? ''}`;

/** Whether a block links page numbers: an entry of the index. */
const hasPageLink = (block: VDTBlock): boolean => block.lines.some((l) => l.segments?.some((g) => g.pageLink !== undefined));

const lineKey = (page: number, x: number, y: number): string => `${page}|${x.toFixed(2)}|${y.toFixed(2)}`;

/** The language a chapter document is written in. */
export function docLanguage(config: ResolvedConfig, fallback: string): string {
  const h = config.bodyText.hyphenation;
  return canonicalLocaleTag(config.locale) ?? canonicalLocaleTag(h.tag) ?? canonicalLocaleTag(fallback) ?? 'en';
}

interface OpenList {
  depth: number;
  kind: VDTBlock['listKind'];
  node: ListNode;
  lastItem?: ListItemNode;
}

/** A sequence of blocks: the document, or a box. */
interface Container {
  nodes: Node[];
  lists: OpenList[];
  quote?: QuoteNode;
  toc?: TocNode;
  /** The top-level node holding the container (undefined: the file). */
  top?: Node;
}

interface Sink extends TextSink {
  top: Node;
  file: FileModel;
}

/** A stanza of a poem set line by line being read, across the fragments
 *  of its block (#620). */
interface OpenCode {
  node: CodeNode;
  top: Node;
}

interface OpenStanza {
  node: StanzaNode;
  top: Node;
  /** Where the last line's text goes: its turnovers run on there. */
  sink?: TextSink;
}

/** A poem being read, across the fragments of its block. */
interface OpenVerse {
  node: VerseNode;
  top: Node;
  /** The bayt and hemistich the last line set, and where its text goes:
   *  a hemistich wider than the measure runs on over several lines. */
  bayt?: number;
  part?: string;
  sink?: TextSink;
}

export function walkBook(docs: readonly VDTDocument[], options: WalkOptions): BookModel {
  const book: BookModel = {
    files: [],
    headings: [],
    anchors: new Map(),
    resources: new Map(),
    lists: [],
    pages: new Map(),
    notes: new Map(),
    images: new Set(),
    altText: false,
    missingAlt: false,
    maths: false,
    verse: false,
    dots: new Set(),
  };
  const counters = { heading: 0, block: 0 };
  docs.forEach((doc, i) => new DocWalker(book, doc, i, options, counters).walk());
  return book;
}

class DocWalker {
  private readonly offset: number;
  private readonly lang: string;
  private readonly dir?: 'rtl';
  private readonly config: ResolvedConfig;
  private readonly bodyPx: number;
  /** Ids of the boxes (`:::callout`) of the document. */
  private readonly calloutIds = new Set<number>();
  /** Inline anchors by the line they sit on. */
  private readonly lineAnchors = new Map<string, string[]>();
  /** Source ranges of the `:::index` directives: every entry block a
   *  directive expands into carries its range, the entries with only a
   *  cross-reference (`See …`) too, which have no page link. */
  private readonly indexRanges = new Set<string>();
  private readonly partMarks: NonNullable<VDTDocument['partMarks']>;
  /** Whether the engine named the paragraph styles of the blocks
   *  (`VDTBlock.paragraphStyleId`, `VDTBlock.indexLevel`): an older
   *  document's are told from their faces (`paragraphStyleOf`). */
  private readonly styleHints: boolean;
  private file?: FileModel;
  private root!: Container;
  private readonly lastLevel = new Map<FileModel, number>();
  private lastContainer?: Container;
  private callouts = new Map<number, { node: CalloutNode; state: Container }>();
  private readonly sinks = new Map<string, Sink>();
  private readonly verses = new Map<string, OpenVerse>();
  private readonly stanzas = new Map<string, OpenStanza>();
  private readonly codes = new Map<string, OpenCode>();
  /** The numbers printed beside lines (#621), by block id and line
   *  index: a line of verse carries its own. */
  private readonly lineNumbers = new Map<string, string>();
  private readonly tables = new Map<string, TableNode>();
  private readonly figures = new Set<string>();
  /** Last paragraph pushed in each container, to mark non-tail paragraphs of a
   *  `:::paragraphs` group (#2100). */
  private readonly lastPara = new WeakMap<Container, { node: ParagraphNode; style?: string; contentIndex?: number; pageIndex: number; bottom: number }>();
  /** Text blocks read so far, with their content index: where floats go. */
  private readonly flow: { index: number; top: Node; file: FileModel }[] = [];
  private readonly placedAfter = new Map<Node, Node>();
  private readonly notes = new Map<string, NoteModel & { sink: TextSink }>();
  private readonly seenNotes = new Set<string>();
  private readonly consumedOpeners = new Set<number>();
  private pendingPages: number[] = [];
  private floating = false;
  private partKey?: string;
  /** The palette overrides of the part in force. */
  private palette?: Record<string, string>;
  private fileCount = 0;
  /** The first half of a spread, waiting for the other (#567). */
  private spreadHalf?: VDTComicPage;

  /** Figures and boxes text wraps round (#627), by block id. */
  private readonly wraps = new Map<string, WrapFloat>();
  /** The frames of the composed pages read so far (#862), by the id of
   *  the box each frame's blocks open with. */
  private readonly frameBoxes = new Map<string, VDTFrame>();
  /** The exercises' data for the exercise script (#1231), in the flow's
   *  units, and their boxes by their own container id. */
  private readonly exerciseData?: ExerciseData;
  private readonly exerciseBoxes = new Map<number, { record: ExerciseRecord; outer: boolean }>();

  constructor(
    private readonly book: BookModel,
    private readonly doc: VDTDocument,
    private readonly index: number,
    options: WalkOptions,
    private readonly counters: { heading: number; block: number },
  ) {
    this.offset = doc.pageIndexOffset ?? 0;
    this.config = doc.config;
    this.lang = docLanguage(doc.config, options.language);
    if (doc.config.direction === 'rtl') this.dir = 'rtl';
    this.bodyPx = dimensionToPx(doc.config.bodyText.fontSize, doc.config.page.dpi);
    this.partMarks = [...(doc.partMarks ?? [])].sort((a, b) => a.afterContentIndex - b.afterContentIndex);
    this.palette = doc.partStart?.palette;
    const frames = [...doc.blocks, ...doc.pages.flatMap((p) => p.floats ?? [])].filter((b) => b.type === 'callout');
    for (const f of frames) {
      if (f.containerId !== undefined) this.calloutIds.add(f.containerId);
      for (const id of f.calloutPath ?? []) this.calloutIds.add(id);
    }
    for (const b of doc.blocks) {
      if (b.sourceStart !== undefined && hasPageLink(b)) this.indexRanges.add(rangeKey(b));
    }
    for (const page of doc.pages) {
      for (const m of page.lineNumberMarks ?? []) this.lineNumbers.set(`${m.blockId}\u0000${m.lineIndex}`, m.label);
      // What text wrapped round (#627), by the block that wraps it: its
      // side on the sheet (a right-to-left book's flow is mirrored) and
      // its share of the column.
      for (const col of page.columns) {
        for (const ex of col.exclusions ?? []) {
          if (!(col.bbox.width > 0)) continue;
          const flowLeft = ex.side === 'left';
          this.wraps.set(ex.ownerId, {
            side: flowLeft !== (this.dir === 'rtl') ? 'left' : 'right',
            width: Math.round(((ex.width - ex.gap) / col.bbox.width) * 1000) / 10,
            gap: Math.round((ex.gap / col.bbox.width) * 1000) / 10,
          });
        }
      }
    }
    const exercises = exerciseDataOf(doc);
    if (exercises) {
      // Grids are drawn at their printed size in CSS pixels.
      this.exerciseData = { ...exercises, flow: true, pxPerPt: CSS_PX_PER_PT, bodyPx: dimensionToPx(doc.config.bodyText.fontSize, 96) };
      for (const r of exercises.exercises) {
        this.exerciseBoxes.set(r.id, { record: r, outer: true });
        for (const box of [...r.slots.map((sl) => sl.box), ...(r.grids ?? []).map((g) => g.box)]) {
          if (box !== undefined && !this.exerciseBoxes.has(box)) this.exerciseBoxes.set(box, { record: r, outer: false });
        }
      }
    }
    this.styleHints = [...doc.blocks, ...doc.pages.flatMap((p) => p.floats ?? [])].some((b) => b.paragraphStyleId !== undefined || b.indexLevel !== undefined);
    for (const a of doc.anchors ?? []) {
      if (a.kind !== 'anchor') continue;
      const key = lineKey(a.pageIndex, a.x, a.y);
      const ids = this.lineAnchors.get(key) ?? [];
      ids.push(a.id);
      this.lineAnchors.set(key, ids);
    }
  }

  walk(): void {
    const floats: VDTBlock[][] = [];
    for (const page of this.doc.pages) {
      const bookIndex = this.offset + page.index;
      if (page.partInfo) {
        const key = `${page.partInfo.number}\u0000${page.partInfo.title}`;
        if (key !== this.partKey) this.openPart(page.partInfo.number, page.partInfo.title, bookIndex, page.partInfo.palette);
      } else if (this.file?.kind === 'part') {
        this.newFile('chapter');
      }
      if (!this.file) this.newFile('chapter');
      this.book.pages.set(bookIndex, { loc: { file: this.file!, id: '' }, label: page.pageLabel || String(page.pageNumberValue) });
      this.pendingPages.push(bookIndex);
      for (const col of page.columns) {
        for (const block of col.blocks) this.place(block, this.root);
      }
      if (page.comic) this.comicPage(page.comic);
      // A composed page's frames are its text, read now (#862).
      const frameIds = page.composed ? this.composedPage(page) : undefined;
      // Floats: footnotes are collected now; the rest is read later, in
      // groups (a floated box with its content).
      let group: VDTBlock[] = [];
      const flush = () => {
        if (group.length > 0) floats.push(group);
        group = [];
      };
      for (const f of [...(page.floats ?? []), ...page.marginNotes]) {
        if (f.footnoteNote !== undefined) {
          this.note(f);
          continue;
        }
        if (frameIds?.has(f.id)) continue;
        if (group.length > 0 && (f.containerId === undefined || f.containerId !== group[0]!.containerId)) flush();
        group.push(f);
        if (f.containerId === undefined) flush();
      }
      flush();
    }
    // A spread's half with no partner (the document ends with it).
    if (this.spreadHalf) this.comic(this.spreadHalf, this.root);
    this.spreadHalf = undefined;
    for (const g of floats) this.readFloat(g);
    // Page starts with no text after them: at the end of the last file.
    this.flushPages();
    this.finishNotes();
    this.markPullQuotes();
    // Anchors no line holds: at the start of their page.
    for (const a of this.doc.anchors ?? []) {
      if (this.book.anchors.has(a.id)) continue;
      const page = this.book.pages.get(this.offset + a.pageIndex);
      if (page) this.book.anchors.set(a.id, page.loc);
    }
  }

  // --- files ---------------------------------------------------------------

  private newFile(kind: FileModel['kind']): FileModel {
    const file: FileModel = {
      href: '',
      itemId: '',
      kind,
      doc: this.index,
      nodes: [],
      notes: [],
      lang: this.lang,
      ...(this.dir ? { dir: this.dir } : {}),
      ...(this.palette && Object.keys(this.palette).length > 0 ? { palette: this.palette } : {}),
    };
    this.fileCount++;
    this.book.files.push(file);
    this.file = file;
    this.root = { nodes: file.nodes, lists: [] };
    this.lastContainer = undefined;
    this.callouts = new Map();
    return file;
  }

  /** A part opener: a document of its own with the part's title. A file
   *  holding nothing but page starts becomes the opener. */
  private openPart(number: string, title: string, bookIndex: number, palette: Record<string, string> | undefined): void {
    this.partKey = `${number}\u0000${title}`;
    this.palette = palette;
    const reuse = this.file && this.file.nodes.every((n) => n.k === 'marker');
    const file = reuse ? this.file! : this.newFile('part');
    file.kind = 'part';
    if (palette && Object.keys(palette).length > 0) file.palette = palette;
    else delete file.palette;
    const id = `part-${++this.counters.heading}`;
    const label = [number, title].filter((s) => s.trim()).join(' ');
    const inl: InlineItem[] = [...this.takePages()];
    if (number.trim()) inl.push({ t: 'raw', xhtml: `<span class="pt-part-number">${escapeText(number)}</span>` }, { t: 'text', text: ' ', fmt: {} });
    inl.push({ t: 'text', text: title, fmt: {} });
    const node: HeadingNode = { k: 'h', level: 1, id, inl, cls: ['pt-part-title'] };
    file.nodes.push(node);
    file.title ??= label;
    this.lastLevel.set(file, 1);
    this.book.headings.push({ file, id, level: 0, label, page: bookIndex, listed: true });
  }

  // --- page starts ---------------------------------------------------------

  /** The page starts waiting for text, as items (none while a float is
   *  read: a float is no page's start). Registers where they landed. */
  private takePages(): InlineItem[] {
    if (this.floating || this.pendingPages.length === 0) return [];
    const out: InlineItem[] = [];
    for (const bookIndex of this.pendingPages) {
      const page = this.book.pages.get(bookIndex)!;
      page.loc = { file: this.file!, id: `page-${bookIndex + 1}` };
      out.push({ t: 'page', bookIndex });
    }
    this.pendingPages = [];
    return out;
  }

  private flushPages(): void {
    const items = this.takePages();
    if (items.length > 0) this.file!.nodes.push({ k: 'marker', inl: items });
  }

  // --- comic pages -----------------------------------------------------------

  /** A comic page (#565), or a half of a spread (#567): the first half
   *  waits for the other, and the two are read as one comic, each panel
   *  once (a panel across the spine whole). */
  private comicPage(comic: VDTComicPage): void {
    const pending = this.spreadHalf;
    this.spreadHalf = undefined;
    if (pending && isComicSpreadPartner(pending, comic)) {
      const [left, right] = pending.spread === 'left' ? [pending, comic] : [comic, pending];
      this.comic(joinComicSpread(left, right), this.root);
      return;
    }
    if (pending) this.comic(pending, this.root);
    if (comic.spread) this.spreadHalf = comic;
    else this.comic(comic, this.root);
  }

  /** A comic (#565): each panel's picture, cropped as printed, then its
   *  lettering as text, in reading order — a character's words after
   *  their name, captions as narration, sound effects set apart. A strip
   *  (`block`) goes where it stands in the text. */
  private comic(comic: VDTComicPage, root: Container, block?: VDTBlock): void {
    const cast = this.config.comics?.cast;
    const pageDir = comic.direction === (this.dir ?? 'ltr') ? undefined : comic.direction;
    const node: ComicNode = { k: 'comic', pre: this.takePages(), ...(pageDir ? { dir: pageDir } : {}), panels: [] };
    for (const panel of comic.panels) {
      for (const art of [panel.art, panel.pop]) if (art) this.book.images.add(art.fileId);
      if (panel.art) {
        if (panel.altText) this.book.altText = true;
        else this.book.missingAlt = true;
      }
      let id: string | undefined;
      if (panel.id && !this.book.anchors.has(panel.id)) {
        id = idOf('a-', panel.id);
        this.book.anchors.set(panel.id, { file: this.file!, id });
      }
      const lines = comic.balloons
        .filter((b) => b.panelIndex === panel.index)
        .map((b) => {
          const kind = comicBalloonKind(b);
          return {
            kind,
            ...(kind === 'speech' && b.speaker ? { speaker: comicSpeakerName(b.speaker, cast) } : {}),
            text: comicBalloonText(b),
          };
        })
        .filter((l) => l.text.length > 0);
      node.panels.push({ panel, ...(id ? { id } : {}), lines });
    }
    const caption = block?.stripCaption;
    if (block && caption) {
      const ctx = this.ctx({ fontString: block.fontString });
      const sink: TextSink = { inl: [] };
      for (const l of block.lines.slice(caption.firstLine, caption.firstLine + caption.lineCount)) appendLine(sink, l, ctx);
      let id: string | undefined;
      if (caption.id && !this.book.resources.has(caption.id)) {
        id = idOf('res-', caption.id);
        this.book.resources.set(caption.id, { file: this.file!, id });
      }
      node.caption = { inl: sink.inl, above: caption.position === 'above', ...(id ? { id } : {}) };
    }
    if (block) {
      const state = this.enter(block, root);
      state.nodes.push(node);
      this.record(block, this.topOf(state, node));
      return;
    }
    this.lastContainer = undefined;
    root.nodes.push(node);
  }

  // --- composed pages -------------------------------------------------------

  /**
   * A composed page (#862, DESIGN §8): a section that opens with the page's
   * start and holds its frames in Markdown order — each frame's story (a
   * frame and the frames its `next` chain goes on in) one box, with the
   * frame's callout style, its pictures and their labels inside — read as
   * the page's text, so floats and the next pages come after it. The
   * template's decoration is left out. Returns the ids of the frames'
   * blocks, which the page's floats skip.
   */
  private composedPage(page: VDTPage): Set<string> {
    const composed = page.composed!;
    this.book.composed = true;
    const ids = new Set<string>();
    // A page added by continuation (#859) holds the rest of stories read
    // on the pages before it: their blocks go on in those stories' boxes
    // (by container id), so the section is the one already open.
    const goesOn = composed.continuationOf !== undefined;
    let section: Container = this.root;
    if (!goesOn) {
      const node: ComposedNode = { k: 'composed', template: composed.template, pre: this.takePages(), children: [] };
      this.root.nodes.push(node);
      section = { nodes: node.children, lists: [], top: node };
    }
    this.lastContainer = undefined;
    const order = composedReadingOrder(composedPaintOrder(page));
    for (const item of order) {
      if (item.kind !== 'frame') continue;
      for (const id of item.frame.blockIds) ids.add(id);
      const box = item.frame.blockIds[0];
      if (box !== undefined && !this.frameBoxes.has(box)) this.frameBoxes.set(box, item.frame);
    }
    for (const item of order) {
      // The facing page's half of a frame across a spread's spine (#861)
      // is a painted copy: the frame is read on the other page.
      if (item.kind !== 'frame' || item.facing) continue;
      for (const block of item.blocks) this.place(block, section);
    }
    this.lastContainer = undefined;
    return ids;
  }

  // --- containers ----------------------------------------------------------

  private calloutState(cid: number, path: readonly number[], root: Container): Container {
    let entry = this.callouts.get(cid);
    if (!entry) {
      const node: CalloutNode = { k: 'callout', children: [] };
      root.nodes.push(node);
      entry = { node, state: { nodes: node.children, lists: [], top: root.top ?? node } };
      this.callouts.set(cid, entry);
    }
    for (const id of path) {
      let inner = this.callouts.get(id);
      if (!inner) {
        const node: CalloutNode = { k: 'callout', children: [] };
        entry.state.nodes.push(node);
        inner = { node, state: { nodes: node.children, lists: [], top: entry.state.top } };
        this.callouts.set(id, inner);
      }
      entry = inner;
    }
    return entry.state;
  }

  /** The container a block goes into, its grouping state brought in step
   *  (lists, quotation and contents close on any other block). */
  private enter(block: VDTBlock, root: Container): Container {
    const cid = block.containerId;
    const state = cid !== undefined && this.calloutIds.has(cid) ? this.calloutState(cid, block.calloutPath ?? [], root) : root;
    if (state !== this.lastContainer || block.type === 'callout') {
      state.lists = [];
      state.quote = undefined;
      state.toc = undefined;
    }
    this.lastContainer = state;
    const toc = isTocRow(block);
    if (block.type !== 'listItem' || toc) state.lists = [];
    if (block.type !== 'blockquote') state.quote = undefined;
    if (!toc) state.toc = undefined;
    return state;
  }

  private topOf(state: Container, node: Node): Node {
    return state.top ?? node;
  }

  private record(block: VDTBlock, top: Node): void {
    if (this.floating || block.contentIndex === undefined) return;
    this.flow.push({ index: block.contentIndex, top, file: this.file! });
  }

  // --- blocks --------------------------------------------------------------

  private ctx(block: Pick<VDTBlock, 'fontString'>): InlineContext {
    const cjk = this.config.cjk;
    const vertical = this.config.layout.writingMode === 'vertical-rl';
    return {
      doc: this.index,
      lang: this.lang,
      basePx: fontPx(block.fontString),
      ...(vertical ? { vertical } : {}),
      // Japanese only (#428): what Chinese vertical books export stays as
      // it was.
      ...(vertical && cjk?.region === 'japan' ? { tcy: { region: cjk.region, uprightDigits: cjk.uprightDigits } } : {}),
      ...(cjk?.spaceAfterQuestion ? { spaceAfterQuestion: true } : {}),
      dotsClass: (cls) => this.book.dots.add(cls),
      noteRef: (id) => {
        const key = `${this.index}:${id}`;
        if (!this.book.notes.has(key)) this.book.notes.set(key, { file: this.file!, id: idOf('fn-', id) });
        if (this.seenNotes.has(id)) return false;
        this.seenNotes.add(id);
        return true;
      },
    };
  }

  /** Items to set before a line: the anchors the line holds. */
  private anchorsAt(block: VDTBlock, line: VDTLine): InlineItem[] {
    const ids = this.lineAnchors.get(lineKey(block.pageIndex, line.bbox.x, line.bbox.y));
    if (!ids) return [];
    const out: InlineItem[] = [];
    for (const id of ids) {
      if (this.book.anchors.has(id)) continue;
      const elemId = idOf('a-', id);
      this.book.anchors.set(id, { file: this.file!, id: elemId });
      out.push({ t: 'anchor', id: elemId });
    }
    return out;
  }

  private appendBlockLines(sink: TextSink, block: VDTBlock, lines: readonly VDTLine[] = block.lines, before: InlineItem[] = []): void {
    const ctx = this.ctx(block);
    if (lines.some((l) => l.tabbed)) this.book.tabs = true;
    appendLines(sink, lines, ctx, (line, i) => [...(i === 0 ? before : []), ...this.anchorsAt(block, line)]);
  }

  private place(block: VDTBlock, root: Container): void {
    if (block.footnoteNote !== undefined) {
      this.note(block);
      return;
    }
    // A part set without a divider page opens with the first block after
    // its fence.
    if (!this.floating && block.contentIndex !== undefined) {
      while (this.partMarks.length > 0 && block.contentIndex > this.partMarks[0]!.afterContentIndex) {
        const mark = this.partMarks.shift()!;
        this.openPart(mark.number, mark.title, this.offset + block.pageIndex, mark.palette);
        this.newFile('chapter');
        root = this.root;
      }
    }
    if (block.type === 'callout') {
      this.calloutFrame(block, root);
      return;
    }
    const key = this.textKey(block);
    const verse = this.verses.get(key);
    if (verse) {
      this.enter(block, root);
      this.verseLines(verse, block);
      this.record(block, verse.top);
      return;
    }
    const stanza = this.stanzas.get(key);
    if (stanza) {
      this.enter(block, root);
      this.stanzaLines(stanza, block);
      this.record(block, stanza.top);
      return;
    }
    if (block.type === 'code') {
      this.code(block, root, key);
      return;
    }
    const sink = this.sinks.get(key);
    if (sink && block.indexLevel !== undefined && block.lines.some((l) => l.indexLevel !== undefined)) {
      // An index block's fragment that starts entries of its own.
      this.indexEntries(block, this.enter(block, root), key, sink);
      return;
    }
    if (sink) {
      this.enter(block, root);
      const pages = this.takePages();
      this.appendBlockLines(sink, block, block.lines, pages);
      this.record(block, sink.top);
      return;
    }
    if (block.type === 'resource') {
      // A strip (`:::strip`): a comic in the text.
      if (block.comic) this.comic(block.comic, root, block);
      else this.resource(block, root);
      return;
    }
    if (block.type === 'mathDisplay') {
      this.math(block, root);
      return;
    }
    if (block.type === 'score') {
      this.score(block, root);
      return;
    }
    if (isTocRow(block)) {
      // A head row repeated where a cut contents block goes on (#850):
      // the reflowed contents is not cut.
      if (block.tocEntry?.continued || block.tocPart?.continued) return;
      this.tocRow(block, root, key);
      return;
    }
    const hasText = block.lines.some((l) => l.text.length > 0 || (l.segments?.length ?? 0) > 0);
    if (!hasText && !(block.type === 'heading' && block.designOverlay)) return;
    switch (block.type) {
      case 'heading':
        this.heading(block, root, key);
        break;
      case 'listItem':
        this.listItem(block, root, key);
        break;
      case 'blockquote':
        this.quote(block, root, key);
        break;
      default:
        this.paragraph(block, root, key);
    }
  }

  /** The key the fragments of one text block share: the head's id (a
   *  continuation adds `-cont-N`); inside a box split across pages, where
   *  each fragment numbers its children afresh, the box and the content
   *  index. */
  private textKey(block: VDTBlock): string {
    const cid = block.containerId;
    if (cid !== undefined && this.calloutIds.has(cid) && block.contentIndex !== undefined && block.type !== 'heading' && block.type !== 'resource') {
      return `box:${cid}:${(block.calloutPath ?? []).join('.')}:${block.contentIndex}`;
    }
    return fragmentKey(block);
  }

  private newSink(key: string, inl: InlineItem[], top: Node): Sink {
    const sink: Sink = { inl, top, file: this.file! };
    this.sinks.set(key, sink);
    return sink;
  }

  private calloutFrame(block: VDTBlock, root: Container): void {
    const cid = block.containerId;
    if (cid === undefined) return;
    this.enter(block, root);
    const path = block.calloutPath ?? [];
    this.calloutState(cid, path, root);
    const own = this.callouts.get(path.length > 0 ? path[path.length - 1]! : cid)!.node;
    // A frame of a composed page (#862): its story takes the name and the
    // style of the frame it starts in (a frameless frame has none).
    const frame = path.length === 0 ? this.frameBoxes.get(block.id) : undefined;
    if (frame) {
      if (own.frame === undefined) {
        own.frame = frame.name;
        if (frame.writingMode !== undefined) {
          // The box as the page shows it: its lines run along its height
          // (a vertical frame) or its width (a horizontal card).
          const box = framePageRect(frame);
          const along = frame.writingMode === 'vertical-rl' ? box.height : box.width;
          own.frameMode = { mode: frame.writingMode, em: Math.round((along / this.bodyPx) * 100) / 100 };
        }
        if (frame.styleId) {
          own.styleId = frame.styleId;
          (this.book.frameStyles ??= new Set()).add(frame.styleId);
        }
      }
    } else if (block.callout?.styleId) {
      own.styleId = block.callout.styleId;
    }
    // A box of an exercise (#1231): the outer one carries the record, a
    // drawn one its picture (its design's texts are no title).
    const ownId = path.length > 0 ? path[path.length - 1]! : cid;
    const exercise = this.exerciseBoxes.get(ownId);
    if (exercise && this.exerciseData && own.exercise === undefined) {
      own.exercise = exercise.outer
        ? { id: exercise.record.id, box: ownId, record: exercise.record, data: this.exerciseData }
        : { id: exercise.record.id, box: ownId, drawn: drawnBoxSvg(block, this.config.page.dpi, dimensionToPx(this.config.bodyText.fontSize, 96)) };
    }
    if (own.exercise?.drawn) {
      this.lastContainer = undefined;
      return;
    }
    const wrap = this.wraps.get(block.id);
    if (wrap && own.wrap === undefined) {
      own.wrap = wrap;
      this.book.wraps = true;
    }
    if ((block.callout?.part ?? 0) === 0) {
      own.icon ??= calloutIcon(this.config, block, own.styleId, this.book);
      const title = own.title === undefined ? calloutTitle(block, own.icon) : '';
      if (title) own.title = title;
    }
    // The box's first content block starts its lists afresh.
    this.lastContainer = undefined;
  }

  private heading(block: VDTBlock, root: Container, key: string): void {
    const state = this.enter(block, root);
    const file = this.file!;
    const last = this.lastLevel.get(file) ?? 0;
    const origLevel = Math.max(1, Math.min(6, block.headingLevel ?? 1));
    const level = Math.min(origLevel, last + 1);
    this.lastLevel.set(file, level);
    const anchor = block.attrs?.id;
    let id: string;
    if (anchor && !this.book.anchors.has(anchor)) {
      id = idOf('a-', anchor);
      this.book.anchors.set(anchor, { file, id });
    } else {
      id = `h-${++this.counters.heading}`;
    }
    const cls: string[] = [];
    if (origLevel !== level) {
      cls.push(`pt-hl-${origLevel}`);
      (this.book.clampedHeadings ??= new Set()).add(origLevel);
    }
    if (block.headingStyleId) cls.push(idOf('hs-', block.headingStyleId));
    // A structural heading (its level hidden) prints nothing but is part
    // of the outline: kept for navigation, out of sight.
    if (block.hidden && block.lines.every((l) => l.bbox.height <= 0)) cls.push('pt-hidden');
    const node: HeadingNode = { k: 'h', level, id, inl: [], ...(cls.length ? { cls } : {}), ...(block.direction ? { dir: block.direction } : {}) };
    state.nodes.push(node);
    const top = this.topOf(state, node);
    const sink = this.newSink(key, node.inl, top);
    const pages = this.takePages();
    if (block.sourceTitle !== undefined) {
      // The title as written (the lines print it transformed, upper case):
      // the stylesheet transforms it again.
      const prefix = block.numberPrefix ? `${block.numberPrefix}${block.numberSeparator ?? ' '}` : '';
      node.inl.push(...pages, { t: 'text', text: prefix + block.sourceTitle, fmt: {} });
      sink.prev = block.lines[block.lines.length - 1];
    } else if (block.lines.length > 0) {
      this.appendBlockLines(sink, block, block.lines, pages);
    } else {
      const text = (block.designOverlay?.blocks ?? [])
        .flatMap((b) => (b.kind === 'text' && !b.artifact ? [b.lines.map((l) => l.text).join(' ')] : []))
        .join(' ');
      node.inl.push(...pages, { t: 'text', text, fmt: {} });
    }
    this.record(block, top);
    const label = plainText(node.inl);
    // Emit non-artifact `{attr.*}` metadata from a heading's advancedDesign
    // slot (including page-spanning `openerBand` designs, #2099, #2101) so
    // reflowable readers don't lose content carried by heading attributes.
    const pageOpener = block.hidden && block.attrs && !this.consumedOpeners.has(block.pageIndex)
      ? this.doc.pages[block.pageIndex]?.openerBand
      : undefined;
    const design = block.designOverlay ?? pageOpener;
    if (design && (block.sourceTitle !== undefined || block.lines.length > 0)) {
      if (design === pageOpener) this.consumedOpeners.add(block.pageIndex);
      const seen = new Set<string>([label.trim()]);
      const metaInl: InlineItem[] = [];
      for (const b of design.blocks) {
        if (b.kind !== 'text' || b.artifact || !b.attr) continue;
        const raw = (block.attrs?.[b.attr] ?? b.lines.map((l) => l.text).join(' ')).trim();
        const text = raw.split(/(?:\\n|\r?\n)+/).map((s) => s.trim()).filter(Boolean).join(', ');
        if (!text || seen.has(text)) continue;
        seen.add(text);
        if (metaInl.length > 0) metaInl.push({ t: 'text', text: ' · ', fmt: {} });
        const italic = /\bitalic\b/i.test(b.fontString);
        metaInl.push({ t: 'text', text, fmt: italic ? { italic: true } : {} });
      }
      if (metaInl.length > 0) {
        state.nodes.push({ k: 'p', inl: metaInl, cls: ['pt-heading-meta'], ...(block.direction ? { dir: block.direction } : {}) });
      }
    }
    file.title ??= label;
    const style = block.headingStyleId ? this.config.headingStyles.find((s) => s.id === block.headingStyleId) : undefined;
    const navDepth = Math.max(3, ...this.config.toc.levels.map((l) => l.level));
    this.book.headings.push({
      file,
      id,
      level: block.headingLevel ?? 1,
      label,
      page: this.offset + block.pageIndex,
      listed: style?.toc !== false && (block.headingLevel ?? 1) <= navDepth,
    });
  }

  private paragraph(block: VDTBlock, root: Container, key: string): void {
    const state = this.enter(block, root);
    if (block.indexLevel !== undefined || hasPageLink(block) || (block.sourceStart !== undefined && this.indexRanges.has(rangeKey(block)))) {
      this.indexEntries(block, state, key);
      return;
    }
    if (block.lines.some((l) => l.verse !== undefined)) {
      this.verse(block, state, key);
      return;
    }
    if (block.lines.some((l) => l.verseLine !== undefined)) {
      this.stanza(block, state, key);
      return;
    }
    const node: ParagraphNode = { k: 'p', inl: [], ...(block.direction ? { dir: block.direction } : {}) };
    const cls: string[] = [];
    let paraStyle: string | undefined;
    if (block.bibEntry !== undefined || block.glossEntry !== undefined) {
      if (block.bibEntry !== undefined) cls.push('pt-bib'); // a work
      else node.gloss = true; // a glossary entry (#1961), written in a list (#1988)
      const anchor = block.bibEntry !== undefined ? `ref-${block.bibEntry}` : `gls-${block.glossEntry}`;
      if (!this.book.anchors.has(anchor)) {
        node.id = idOf('a-', anchor);
        this.book.anchors.set(anchor, { file: this.file!, id: node.id });
      }
    } else {
      paraStyle = this.paragraphStyle(block);
      if (paraStyle) cls.push(idOf('ps-', paraStyle));
    }
    if (paraStyle) {
      if (block.containerId !== undefined && this.calloutIds.has(block.containerId)) {
        const ids = [block.containerId, ...(block.calloutPath ?? [])];
        for (let i = ids.length - 1; i >= 0; i--) {
          const sid = this.callouts.get(ids[i]!)?.node.styleId;
          if (sid) {
            (this.book.calloutParaStyles ??= new Set()).add(`${sid}\u0000${paraStyle}`);
            break;
          }
        }
      }
      const prev = this.lastPara.get(state);
      if (prev && prev.style === paraStyle && state.nodes[state.nodes.length - 1] === prev.node) {
        const sameGroup = block.contentIndex !== undefined && prev.contentIndex !== undefined
          ? block.contentIndex === prev.contentIndex + 1
          : prev.pageIndex === block.pageIndex && block.bbox.y - prev.bottom <= 1;
        if (sameGroup) (prev.node.cls ??= []).push('pt-ps-mid');
      }
    }
    // A paragraph a drop cap opens sets no first-line indent.
    if (block.dropCap) cls.push('pt-has-dropcap');
    if (cls.length) node.cls = cls;
    state.nodes.push(node);
    this.lastPara.set(state, { node, style: paraStyle, contentIndex: block.contentIndex, pageIndex: block.pageIndex, bottom: block.bbox.y + block.bbox.height });
    const top = this.topOf(state, node);
    const sink = this.newSink(key, node.inl, top);
    // A drop cap (#623): the initial (and a mark hung before it) in a span
    // of its own right before the first line's text, so the word reads
    // whole; CSS sets it as an initial letter.
    const cap = block.dropCap;
    if (cap) {
      const shape = `${cap.lines}-${cap.sink}`;
      (this.book.dropCaps ??= new Set()).add(shape);
      const font = /^(?:(italic)\s+)?(?:(\d{3}|bold)\s+)?[\d.]+px\s+(\S.*)$/.exec(cap.fontString.trim());
      const decls = [
        // A feature family (#1237) is its base family's: a cap sets letters.
        ...(font ? [`font-family:${capFamily(font[3]!)}`] : []),
        ...(font?.[2] && font[2] !== '400' ? [`font-weight:${font[2]}`] : []),
        ...(font?.[1] ? ['font-style:italic'] : []),
        `color:${cap.color}`,
      ];
      node.inl.push({ t: 'raw', xhtml: `<span class="pt-dropcap pt-dropcap-${shape}" style="${decls.join(';')}">${xmlText((cap.hang?.text ?? '') + cap.text)}</span>` });
    }
    this.appendBlockLines(sink, block, block.lines, this.takePages());
    this.record(block, top);
    if (!this.floating && block.bibEntry !== undefined && !this.book.bibliography && node.id) this.book.bibliography = { file: this.file!, id: node.id };
  }

  /** The paragraph style a block is set in: the one the engine names, or
   *  (an older document) the one its face tells, outside boxes. */
  private paragraphStyle(block: VDTBlock): string | undefined {
    if (this.styleHints) return block.paragraphStyleId;
    if (block.containerId !== undefined && this.calloutIds.has(block.containerId)) return undefined;
    return paragraphStyleOf(block, this.config, this.bodyPx);
  }

  /** A `:::verse` poem (#378): its lines back to bayts. */
  private verse(block: VDTBlock, state: Container, key: string): void {
    const style = this.styleHints ? block.paragraphStyleId : undefined;
    const node: VerseNode = {
      k: 'verse',
      pre: this.takePages(),
      bayts: [],
      ...(style ? { cls: [idOf('ps-', style)] } : {}),
      ...(block.direction ? { dir: block.direction } : {}),
    };
    state.nodes.push(node);
    this.book.verse = true;
    const open: OpenVerse = { node, top: this.topOf(state, node) };
    this.verses.set(key, open);
    this.verseLines(open, block);
    this.record(block, open.top);
  }

  /** A stanza of a poem set line by line (#620): its lines of verse, each
   *  with its indent and the hang of its turnovers, in ems of its text. */
  private stanza(block: VDTBlock, state: Container, key: string): void {
    const style = this.styleHints ? block.paragraphStyleId : undefined;
    const em = fontPx(block.fontString) || this.bodyPx;
    // The hang the print gave a turnover, else the configuration's.
    let hangPx = dimensionToPx(this.config.bodyText.verse.hang, this.config.page.dpi, em);
    for (let i = 1; i < block.lines.length; i++) {
      const line = block.lines[i]!;
      const head = block.lines[i - 1]!;
      if (line.verseLine?.turnover && !head.verseLine?.turnover && !line.segments?.[0]?.inserted) {
        hangPx = Math.abs(line.bbox.x - head.bbox.x);
        break;
      }
    }
    const node: StanzaNode = {
      k: 'stanza',
      pre: this.takePages(),
      lines: [],
      hangEm: hangPx / em,
      ...(style ? { cls: [idOf('ps-', style)] } : {}),
      ...(block.direction ? { dir: block.direction } : {}),
    };
    state.nodes.push(node);
    this.book.stanzas = true;
    const open: OpenStanza = { node, top: this.topOf(state, node) };
    this.stanzas.set(key, open);
    this.stanzaLines(open, block);
    this.record(block, open.top);
  }

  /** A code listing's fragment (#624): a source line opens a line of the
   *  listing, a continuation of a wrapped line runs on in it; the wrap
   *  marker and the numbers are print, left out. */
  private code(block: VDTBlock, root: Container, key: string): void {
    const state = this.enter(block, root);
    let open = this.codes.get(key);
    if (!open) {
      const node: CodeNode = { k: 'code', pre: this.takePages(), lines: [], ...(block.code?.lang ? { lang: block.code.lang } : {}) };
      state.nodes.push(node);
      this.book.code = true;
      open = { node, top: this.topOf(state, node) };
      this.codes.set(key, open);
    }
    const lines = open.node.lines;
    for (const line of block.lines) {
      const runs: CodeRun[] = [];
      for (const seg of line.segments ?? []) {
        if (seg.leader || seg.inserted) continue;
        const text = seg.kind === 'space' && seg.labelTab ? '\t' : seg.text;
        if (!text) continue;
        runs.push({ text, ...(seg.color ? { color: seg.color } : {}), ...(seg.bold ? { bold: true } : {}), ...(seg.italic ? { italic: true } : {}) });
      }
      const info = line.codeLine;
      if (info?.continued && lines.length > 0) {
        lines[lines.length - 1]!.runs.push(...runs);
        continue;
      }
      lines.push({ runs, ...(info?.number !== undefined ? { num: info.number } : {}), ...(info?.highlight ? { highlight: true } : {}), ...(info?.callouts ? { conums: info.callouts } : {}) });
    }
    this.record(block, open.top);
  }

  /** The lines of a stanza's fragment: a line of verse opens a line, its
   *  turnovers run on in it (the mark of a turnover set flush right is
   *  print, left out). Page starts waiting for text open the next line. */
  private stanzaLines(open: OpenStanza, block: VDTBlock): void {
    const ctx = this.ctx(block);
    const em = fontPx(block.fontString) || this.bodyPx;
    block.lines.forEach((line, i) => {
      const before = [...this.takePages(), ...this.anchorsAt(block, line)];
      const v = line.verseLine;
      const segs = (line.segments ?? []).filter((g, j) => !(j === 0 && v?.turnover && g.inserted));
      if (v?.turnover && open.sink) {
        appendLine(open.sink, line, ctx, before, segs);
        return;
      }
      // The number the print sets beside the line (#621), if any.
      const num = this.lineNumbers.get(`${block.id}\u0000${i}`);
      if (num !== undefined) this.book.lineNumbers = true;
      const verseLine: VerseLineNode = { inl: [], indentEm: (v?.indent ?? 0) / em, ...(num !== undefined ? { num } : {}) };
      open.node.lines.push(verseLine);
      open.sink = { inl: verseLine.inl };
      appendLine(open.sink, line, ctx, before, segs);
    });
  }

  /**
   * The lines of a poem's fragment, bayt by bayt (`VDTLine.verse`). A
   * whole bayt's line is cut at its gap (the `labelTab` space; with an
   * ornament, the inserted mark and an empty space follow it); a
   * staggered bayt comes as a ṣadr line and an ʿajuz line; a hemistich
   * broken over lines is joined again. Page starts waiting for text open
   * the next bayt.
   */
  private verseLines(open: OpenVerse, block: VDTBlock): void {
    const ctx = this.ctx(block);
    const bayts = open.node.bayts;
    for (const line of block.lines) {
      const before = [...this.takePages(), ...this.anchorsAt(block, line)];
      const v = line.verse ?? { bayt: -1, part: 'single' as const };
      const segs = line.segments ?? [];
      if (v.part === 'bayt') {
        const gap = segs.findIndex((g) => g.kind === 'space' && g.labelTab);
        const sadr = gap >= 0 ? segs.slice(0, gap) : segs;
        const rest = gap >= 0 ? segs.slice(gap + 1) : [];
        const ornament = rest.find((g) => g.kind === 'text' && g.inserted)?.text;
        const ajuz = rest.filter((g) => !g.inserted && !(g.kind === 'space' && g.labelTab));
        while (ajuz[0]?.kind === 'space') ajuz.shift();
        const bayt = { sadr: [] as InlineItem[], ajuz: [] as InlineItem[], ...(ornament ? { ornament } : {}) };
        bayts.push(bayt);
        appendLine({ inl: bayt.sadr }, line, ctx, before, sadr);
        open.sink = { inl: bayt.ajuz };
        appendLine(open.sink, line, ctx, [], ajuz);
      } else if (open.sink && v.bayt === open.bayt && v.part === open.part) {
        appendLine(open.sink, line, ctx, before, segs);
      } else {
        let bayt = bayts[bayts.length - 1];
        if (!(v.part === 'ajuz' && bayt && v.bayt === open.bayt && open.part === 'sadr')) {
          bayt = { sadr: [], ajuz: [], ...(v.part === 'single' ? { single: true } : {}) };
          bayts.push(bayt);
        }
        open.sink = { inl: v.part === 'ajuz' ? bayt.ajuz : bayt.sadr };
        appendLine(open.sink, line, ctx, before, segs);
      }
      open.bayt = v.bayt;
      open.part = v.part;
    }
  }

  /**
   * A block of the back-of-book index: its group letter, then each entry it
   * holds (the entries with no page of their own that head a sub-entry, and
   * the sub-entry) as a paragraph of its own, classed by depth
   * (`pt-index-l1`, `pt-index-l2`…). The engine marks the first line of
   * each entry with its level (`VDTLine.indexLevel`); in an older document
   * an entry starts on a line set at its level's indent, its turnover lines
   * hanging `turnoverIndent` further in (`indexDirective.ts`). `cont` is
   * the sink of the entry a later fragment's first lines go on.
   */
  private indexEntries(block: VDTBlock, state: Container, key: string, cont?: TextSink): void {
    let lines = block.lines;
    const pages = this.takePages();
    const hinted = block.indexLevel !== undefined;
    const entries: { level: number; lines: VDTLine[] }[] = [];
    if (hinted) {
      // Lines before the first entry: the run-on of the entry `cont` holds,
      // or the group's letter.
      const first = lines.findIndex((l) => l.indexLevel !== undefined);
      const lead = first < 0 ? lines : lines.slice(0, first);
      if (lead.length > 0 && cont) {
        this.appendBlockLines(cont, block, lead, pages.splice(0));
      } else if (lead.length > 0) {
        const group: ParagraphNode = { k: 'p', inl: [], cls: ['pt-index-group'] };
        state.nodes.push(group);
        this.appendBlockLines({ inl: group.inl }, block, lead, pages.splice(0));
      }
      for (const line of first < 0 ? [] : lines.slice(first)) {
        if (line.indexLevel !== undefined) entries.push({ level: line.indexLevel, lines: [line] });
        else entries[entries.length - 1]!.lines.push(line);
      }
    } else {
      // A group letter of the index, set as the first line of its first
      // entry in a face of its own: a paragraph of its own.
      const head = lines[0]!.segments ?? [];
      const letter = lines.length > 1 && head.some((g) => g.kind === 'text') && head.every((g) => g.kind === 'space' || (g.fontString !== undefined && g.pageLink === undefined));
      if (letter) {
        const group: ParagraphNode = { k: 'p', inl: [], cls: ['pt-index-group'] };
        state.nodes.push(group);
        this.appendBlockLines({ inl: group.inl }, block, lines.slice(0, 1), pages.splice(0));
        lines = lines.slice(1);
      }
      const cfg = this.config.index;
      const dpi = this.config.page.dpi;
      const sizePx = dimensionToPx(cfg.fontSize, dpi, this.bodyPx);
      const indentPx = dimensionToPx(cfg.indent, dpi, sizePx);
      const turnoverPx = dimensionToPx(cfg.turnoverIndent, dpi, sizePx);
      let lastX = 0;
      for (const line of lines) {
        const x = line.bbox.x - block.bbox.x;
        const last = entries[entries.length - 1];
        if (last && Math.abs(x - (lastX + turnoverPx)) < 1) {
          last.lines.push(line);
        } else {
          entries.push({ level: indentPx > 0 ? Math.max(0, Math.round(x / indentPx)) : 0, lines: [line] });
          lastX = x;
        }
      }
    }
    let top: Node | undefined;
    for (const [i, entry] of entries.entries()) {
      const node: ParagraphNode = {
        k: 'p',
        inl: [],
        cls: ['pt-index-entry', ...(entry.level > 0 ? [`pt-index-l${Math.min(entry.level, 3)}`] : [])],
        ...(block.direction ? { dir: block.direction } : {}),
      };
      state.nodes.push(node);
      top = this.topOf(state, node);
      // The last entry takes the lines of the block's next fragment.
      const sink = i === entries.length - 1 ? this.newSink(key, node.inl, top) : { inl: node.inl };
      this.appendBlockLines(sink, block, entry.lines, i === 0 ? pages : []);
      if (!this.floating && !this.book.index) this.book.index = { file: this.file!, id: (node.id ??= `b-${++this.counters.block}`) };
    }
    if (top) this.record(block, top);
  }

  private quote(block: VDTBlock, root: Container, key: string): void {
    const state = this.enter(block, root);
    if (!state.quote) {
      state.quote = { k: 'quote', children: [] };
      state.nodes.push(state.quote);
    }
    const node: ParagraphNode = { k: 'p', inl: [], ...(block.direction ? { dir: block.direction } : {}) };
    state.quote.children.push(node);
    const top = this.topOf(state, state.quote);
    const sink = this.newSink(key, node.inl, top);
    this.appendBlockLines(sink, block, block.lines, this.takePages());
    this.record(block, top);
  }

  private listItem(block: VDTBlock, root: Container, key: string): void {
    const state = this.enter(block, root);
    const depth = block.listDepth ?? 1;
    const lists = state.lists;
    while (lists.length > 0 && lists[lists.length - 1]!.depth > depth) lists.pop();
    let top = lists[lists.length - 1];
    if (top && top.depth === depth && top.kind !== block.listKind) {
      lists.pop();
      top = lists[lists.length - 1];
    }
    if (!top || top.depth < depth) {
      const node: ListNode = { k: 'list', ordered: block.listKind === 'ordered', task: block.listKind === 'task', items: [] };
      (top?.lastItem?.children ?? state.nodes).push(node);
      top = { depth, kind: block.listKind, node };
      lists.push(top);
    }
    // A code callout's glyph (#2010) reads as its number.
    const conum = block.bulletChip?.runs.map((r) => r.text).join('');
    const marker = conum ?? [block.prefixText, block.bulletText, block.separatorText].filter(Boolean).join('');
    const item: ListItemNode = {
      inl: [],
      children: [],
      ...(marker ? { marker } : {}),
      ...(conum ? { conum: true as const } : {}),
      ...(block.bulletBox ? { box: { checked: block.bulletBox.checked, stroke: block.bulletBox.stroke / block.bulletBox.side } } : {}),
      ...(block.strikethroughText ? { done: true } : {}),
      ...(block.direction ? { dir: block.direction } : {}),
    };
    top.node.items.push(item);
    top.lastItem = item;
    const topNode = this.topOf(state, lists[0]!.node);
    const sink = this.newSink(key, item.inl, topNode);
    this.appendBlockLines(sink, block, block.lines, this.takePages());
    this.record(block, topNode);
  }

  /** A row of a `:::toc`: its number, its title (the leader and page
   *  number dropped: the row links to the heading instead) and the
   *  subtitle lines under it. */
  private tocRow(block: VDTBlock, root: Container, key: string): void {
    const state = this.enter(block, root);
    // A list of resources (#1949) is a list of its own, apart from the
    // contents and from a list of another type right before it.
    const list = block.tocEntry?.list;
    if (state.toc && state.toc.list !== list) state.toc = undefined;
    if (!state.toc) {
      state.toc = { k: 'toc', pre: this.takePages(), rows: [], ...(list !== undefined ? { list } : {}) };
      state.nodes.push(state.toc);
      if (list === undefined) {
        if (!this.floating && !this.book.contents) this.book.contents = { file: this.file!, id: `toc-${++this.counters.block}` };
      } else if (!this.floating && !this.book.lists.some((l) => l.type === list)) {
        state.toc.id = `list-${++this.counters.block}`;
        this.book.lists.push({ type: list, loc: { file: this.file!, id: state.toc.id }, rows: state.toc.rows });
      }
    }
    const top = this.topOf(state, state.toc);
    if (block.tocPart) {
      const p = block.tocPart;
      const row: TocRowNode = {
        ...(p.number ? { number: p.number } : {}),
        inl: [{ t: 'text', text: p.title, fmt: {} }],
        subtitle: [],
        ...(p.pageIndex !== undefined ? { page: p.pageIndex } : {}),
        part: true,
        title: p.title,
      };
      state.toc.rows.push(row);
      this.record(block, top);
      return;
    }
    const lines = block.lines;
    const isLabel = (s: VDTLineSegment) => s.kind === 'space' || (s.kind === 'text' && s.fontString !== undefined);
    let labelLine = -1;
    let cut = 0;
    for (let i = 0; i < lines.length && labelLine < 0; i++) {
      const segs = lines[i]!.segments ?? [];
      const lastText = [...segs].reverse().find((s) => s.kind !== 'space');
      if (lastText?.kind === 'text' && lastText.fontString !== undefined) {
        labelLine = i;
        cut = segs.length;
        while (cut > 0 && isLabel(segs[cut - 1]!)) cut--;
      }
    }
    const ctx = this.ctx(block);
    const title: TextSink = { inl: [] };
    const subtitle: TextSink = { inl: [] };
    lines.forEach((line, i) => {
      if (labelLine >= 0 && i > labelLine) appendLine(subtitle, line, ctx);
      else appendLine(title, line, ctx, [], i === labelLine ? (line.segments ?? []).slice(0, cut) : undefined);
    });
    const row: TocRowNode = {
      ...(block.bulletText ? { number: block.bulletText } : {}),
      inl: title.inl,
      subtitle: subtitle.inl,
      ...(block.tocEntry?.pageIndex !== undefined ? { page: block.tocEntry.pageIndex } : {}),
      title: plainText(title.inl),
      ...(block.tocEntry?.resourceId !== undefined ? { resource: block.tocEntry.resourceId } : {}),
    };
    state.toc.rows.push(row);
    this.newSink(key, row.inl, top).prev = lines[labelLine >= 0 ? labelLine : lines.length - 1];
    this.record(block, top);
  }

  private math(block: VDTBlock, root: Container): void {
    const state = this.enter(block, root);
    const render = block.mathRender;
    const node: MathNode = {
      k: 'math',
      pre: this.takePages(),
      tex: render?.tex ?? block.tex ?? '',
      svg: '',
    };
    if (render && !render.error) {
      node.svg = mathSvg(render, fontPx(block.fontString), false);
      this.book.maths = true;
    }
    state.nodes.push(node);
    this.record(block, this.topOf(state, node));
  }

  /** The score whose systems the blocks being walked set (#1172). */
  private openScore: ScoreNode | undefined;

  /** One system of a score (#1172): the first opens a score node, the
   *  others join it, so the score reads as one image. */
  private score(block: VDTBlock, root: Container): void {
    const svg = block.lines[0]?.segments?.find((s) => s.kind === 'score')?.scoreSystem?.svg;
    const index = block.score?.index ?? 0;
    if (index > 0 && this.openScore) {
      if (svg) this.openScore.systems.push(svg);
      return;
    }
    const state = this.enter(block, root);
    const node: ScoreNode = { k: 'score', pre: this.takePages(), alt: block.score?.alt ?? '', systems: svg ? [svg] : [], color: block.color };
    this.openScore = node;
    state.nodes.push(node);
    this.record(block, this.topOf(state, node));
  }

  private resource(block: VDTBlock, root: Container): void {
    const rb = block.resourceBlock;
    if (!rb) return;
    const res = rb.resource;
    const state = this.enter(block, root);
    const ctx = this.ctx({ fontString: rb.captionFontString });
    const lines = (ls: readonly VDTLine[]): InlineItem[] => {
      const sink: TextSink = { inl: [] };
      for (const l of ls) appendLine(sink, l, ctx);
      return sink.inl;
    };
    // Its type's caption style (#1550): the side, and the class it hangs on.
    const { above: captionAbove, cls: typeClass } = typeCaption(this.config, res.typeId);
    if (rb.kind === 'table' && rb.table) {
      let node = this.tables.get(res.id);
      if (!node) {
        node = {
          k: 'table',
          id: idOf('res-', res.id),
          pre: this.takePages(),
          caption: lines(rb.captionLines),
          captionAbove,
          note: [],
          headerRows: res.table?.model.headerRowCount ?? 0,
          ...(res.table?.model.columnWidths ? { columnWidths: res.table.model.columnWidths } : {}),
          cells: new Map(),
          ...(typeClass ? { typeClass } : {}),
        };
        // A named table style is a class the stylesheet styles (#625).
        const styleId = res.table?.styleId;
        if (styleId && this.config.tableStyles?.some((st) => st.id === styleId)) node.styleClass = idOf('pt-table-', styleId);
        const style = pickTableStyle(this.config, styleId);
        if (style.borders && style.rules === 'booktabs' && style.groupRules) node.groupRules = true;
        this.tables.set(res.id, node);
        state.nodes.push(node);
        if (!this.book.resources.has(res.id)) this.book.resources.set(res.id, { file: this.file!, id: node.id });
        this.record(block, this.topOf(state, node));
      }
      if (rb.noteLines.length > 0 && node.note.length === 0) node.note = lines(rb.noteLines);
      const cellCtx = this.ctx({ fontString: rb.table.fontString });
      for (const cell of rb.table.cells) {
        const k = `${cell.row}:${cell.col}`;
        if (node.cells.has(k)) continue;
        const sink: TextSink = { inl: [] };
        appendLines(sink, cell.lines, cellCtx);
        const c: TableCellNode = {
          row: cell.row,
          col: cell.col,
          colSpan: cell.colSpan,
          rowSpan: cell.rowSpan,
          header: cell.isHeader,
          align: cell.align,
          verticalAlign: cell.verticalAlign,
          inl: sink.inl,
          ...(cell.background ? { background: cell.background } : {}),
          ...(cell.alternate ? { alternate: true } : {}),
        };
        if (cell.image) {
          const alt = cell.image.altText ?? '';
          c.image = cellImageOf(cell, cell.image, alt);
          this.book.images.add(cell.image.fileId);
          if (alt) this.book.altText = true;
          else this.book.missingAlt = true;
        }
        node.cells.set(k, c);
      }
      return;
    }
    if (this.figures.has(res.id)) return;
    this.figures.add(res.id);
    const caption = lines(rb.captionLines);
    const alt = (res.altText?.trim() || rb.score?.alt || plainCaption(res.caption) || '').trim();
    const wrap = this.wraps.get(block.id);
    const pw = !wrap ? res.placement?.width : undefined;
    let width: number | undefined;
    if (typeof pw === 'number' && pw > 0 && pw < 1) {
      width = pw;
    } else if (pw && typeof pw === 'object' && block.bbox.width > 0 && rb.bodyRect.width > 0) {
      const share = rb.bodyRect.width / block.bbox.width;
      if (share > 0 && share < 0.99) width = share;
    }
    const alignRaw = width !== undefined ? (res.placement?.align ?? 'left') : undefined;
    const align = alignRaw === 'left' || alignRaw === 'start' ? 'start' : alignRaw === 'right' || alignRaw === 'end' ? 'end' : alignRaw === 'center' ? 'center' : undefined;
    const node: FigureNode = {
      k: 'figure',
      id: idOf('res-', res.id),
      pre: this.takePages(),
      ...(rb.fileId ? { fileId: rb.fileId } : {}),
      alt,
      caption,
      captionAbove,
      note: lines(rb.noteLines),
      ...(rb.video ? { video: rb.video } : {}),
      ...(rb.score && rb.score.systems.length > 0 ? { score: { systems: rb.score.systems.map((s) => s.system.svg), color: rb.score.color, ...diagramLinksOf(rb.score) } } : {}),
      ...(wrap ? { wrap } : {}),
      // A `:::figure`'s labels (#862): the picture's text, in label order.
      // A forced break in a label (`Pico Albar \\ 2565 m`) reads as a space.
      ...(rb.labels?.some((l) => labelPlainText(l.text, l.icons)) ? { labels: rb.labels.map((l) => labelPlainText(l.text, l.icons)).filter(Boolean) } : {}),
      ...cropOf(res),
      ...(typeClass ? { typeClass } : {}), ...(rb.href ? { href: rb.href } : {}),
      ...(width !== undefined ? { width } : {}), ...(align ? { align } : {}),
    };
    // The labels the print draws as text, drawn over the picture (#955).
    // The pages of a right-to-left book are laid out mirrored: their
    // labels are given back as they stand on the sheet (#969).
    if (!rb.rotation) {
      const labelsSvg = figureLabelsOverlay(rb, { mirrored: this.dir === 'rtl' });
      if (labelsSvg) {
        node.labelsSvg = labelsSvg;
        this.book.labelLayers = true;
      }
    }
    if (node.wrap) this.book.wraps = true;
    if (rb.fileId) this.book.images.add(rb.fileId);
    if (alt) this.book.altText = true;
    else this.book.missingAlt = true;
    state.nodes.push(node);
    if (!this.book.resources.has(res.id)) this.book.resources.set(res.id, { file: this.file!, id: node.id });
    this.record(block, this.topOf(state, node));
  }

  // --- floats --------------------------------------------------------------

  /** Read a float group where it belongs: after the text block with the
   *  highest content index up to its own, after the floats already read
   *  there; ahead of the document's first block when none comes before. */
  private readFloat(group: VDTBlock[]): void {
    const index = group[0]!.contentIndex;
    let anchor: (typeof this.flow)[number] | undefined;
    if (index !== undefined) {
      for (let i = this.flow.length - 1; i >= 0; i--) {
        if (this.flow[i]!.index <= index) {
          anchor = this.flow[i];
          break;
        }
      }
    }
    // The float is read in the document its anchor is in: the ids it
    // registers (a figure, an anchor in a floated box) belong there.
    const first = this.flow[0];
    const file = anchor?.file ?? first?.file ?? this.file!;
    const temp: Container = { nodes: [], lists: [] };
    const saved = { container: this.lastContainer, file: this.file };
    this.floating = true;
    this.lastContainer = undefined;
    this.file = file;
    try {
      for (const block of group) this.place(block, temp);
    } finally {
      this.floating = false;
      this.lastContainer = saved.container;
      this.file = saved.file;
    }
    if (temp.nodes.length === 0) return;
    if (!anchor) {
      const at = first ? Math.max(0, file.nodes.indexOf(first.top)) : file.nodes.length;
      file.nodes.splice(at, 0, ...temp.nodes);
      return;
    }
    const nodes = file.nodes;
    const after = nodes.indexOf(this.placedAfter.get(anchor.top) ?? anchor.top);
    nodes.splice(after >= 0 ? after + 1 : nodes.length, 0, ...temp.nodes);
    this.placedAfter.set(anchor.top, temp.nodes[temp.nodes.length - 1]!);
  }


  // --- pull quotes ---------------------------------------------------------

  /**
   * Pull quotes: a box of text alone (untitled, or titled with marks
   * alone) whose words (twenty letters or more)
   * the chapter's running text also reads (letters and digits compared,
   * case aside; an ellipsis in the box may stand for words left out) is
   * marked `'echo'`, and the
   * serializer hides it from assistive technology, so its words are read
   * once, where the text has them. A box whose style id names it a pull
   * quote (`pullquote`, `pull-quote`…) but whose words are its own stays
   * readable (`'own'`).
   */
  private markPullQuotes(): void {
    const files = this.book.files.filter((f) => f.doc === this.index);
    const text: string[] = [];
    const boxes: CalloutNode[] = [];
    const collect = (nodes: readonly Node[]): void => {
      for (const n of nodes) {
        switch (n.k) {
          case 'callout':
            // A frame of a composed page is the page's text, never a pull
            // quote (#862).
            if (n.frame !== undefined) collect(n.children);
            else boxes.push(n);
            break;
          case 'composed':
            collect(n.children);
            break;
          case 'p':
          case 'h':
            text.push(plainText(n.inl));
            break;
          case 'quote':
            collect(n.children);
            break;
          case 'list': {
            const items = (list: ListNode): void => {
              for (const item of list.items) {
                text.push(plainText(item.inl));
                collect(item.children);
              }
            };
            items(n);
            break;
          }
          case 'verse':
            for (const b of n.bayts) text.push(plainText(b.sadr), plainText(b.ajuz));
            break;
          case 'stanza':
            for (const l of n.lines) text.push(plainText(l.inl));
            break;
          default:
            break;
        }
      }
    };
    for (const f of files) collect(f.nodes);
    if (boxes.length === 0) return;
    const body = letters(text.join(' '));
    for (const box of boxes) {
      const named = /pull[\s_-]?quote/i.test(box.styleId ?? '');
      // A title of marks alone (a hanging quotation mark) is decoration.
      const echoed = letters(box.title ?? '') === '' && box.children.length > 0 && box.children.every((c) => c.k === 'p' || c.k === 'quote') && echoes(box, body);
      if (echoed) box.pullQuote = 'echo';
      else if (named) box.pullQuote = 'own';
    }
  }

  // --- notes ---------------------------------------------------------------

  private note(block: VDTBlock): void {
    const id = block.footnoteNote!;
    let note = this.notes.get(id);
    if (!note) {
      note = { doc: this.index, id, inl: [], sink: { inl: [] }, ...(block.direction ? { dir: block.direction } : {}) };
      note.inl = note.sink.inl;
      this.notes.set(id, note);
    }
    const saved = this.floating;
    this.floating = true;
    try {
      appendLines(note.sink, block.lines, this.ctx(block));
    } finally {
      this.floating = saved;
    }
  }

  /** Each note goes to the document of its first marker (the last
   *  document when no marker was read). */
  private finishNotes(): void {
    for (const note of this.notes.values()) {
      const loc = this.book.notes.get(`${this.index}:${note.id}`);
      const file = loc?.file ?? this.file!;
      if (!loc) this.book.notes.set(`${this.index}:${note.id}`, { file, id: idOf('fn-', note.id) });
      file.notes.push({ doc: note.doc, id: note.id, inl: note.inl, ...(note.dir ? { dir: note.dir } : {}) });
    }
  }
}

function escapeText(text: string): string {
  return text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
}

/** A drop cap's family as CSS names it: single-quoted, a feature family
 *  as its base family. */
function capFamily(family: string): string {
  const parts = featureFamilyParts(family);
  return (parts.features.length > 0 || parts.axes.length > 0 || parts.instance ? `'${parts.family}'` : family).replace(/"/g, "'");
}

/** The paragraph style a block of a `:::paragraphs` container was set in,
 *  told by its type (the block keeps no style id): a block set otherwise
 *  than the body text whose family, size, slant and alignment match one
 *  style alone. */
function paragraphStyleOf(block: VDTBlock, config: ResolvedConfig, bodyPx: number): string | undefined {
  const px = fontPx(block.fontString);
  const italic = /\bitalic\b/.test(block.fontString);
  const familyOf = (f: string) => primaryFontFamily(f).replace(/^['"]|['"]$/g, '');
  // The family as a whole: a style's figures (#1237) name another family
  // (`Lora@lnum+tnum`) that holds the body's (`Lora`).
  const blockFamily = parseFontString(block.fontString)?.family;
  const sameFamily = (f: string) => (blockFamily !== undefined ? blockFamily === familyOf(f) : block.fontString.includes(familyOf(f)));
  const body = config.bodyText;
  const asBody = Math.abs(px - bodyPx) < 0.01 && !italic && block.textAlign === body.textAlign && sameFamily(body.fontFamily);
  if (asBody) return undefined;
  const matches = config.paragraphStyles.filter((s) => {
    const size = dimensionToPx(s.fontSize, config.page.dpi, bodyPx);
    return Math.abs(size - px) < 0.01 && s.italic === italic && s.textAlign === block.textAlign && sameFamily(s.fontFamily);
  });
  return matches.length === 1 ? matches[0]!.id : undefined;
}
