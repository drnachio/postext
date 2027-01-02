/** In-process Postext. This module has no imports from the 1.x build pipeline. */
import type {
  SessionABI, Capabilities, PrintChecks, PrintCheckScope, CompactInfo, FontOptions, OpenOptions, DocumentInfo, Summary, Edit, Preview, Update, Line, Equation, TabPlacement, RubyReading,
  IdmlMembers, IdmlOpenOptions, IdmlDocumentInfo, PageDesign, ContentInConfig, ContentNotice, ColumnNotice, SliceNotice, FurnitureNotice, OverlapNotice, MediaNotice, MarkupNotice, LineNotice, NameNotice, WrittenNotice, ContentsNotice, SettingNotice, Video,
  BraillePageOptions, Companion, ComposedModule, FrameTextHit, ParagraphOpening, SourceBlock, ReferenceTarget, SessionFont, Fragment, Page, Position, Affinity, Caret, Motion, Offset, Highlight, Hit, Diagnostic, IndexedDiagnostic, UnknownConfigKey, Format, ExportOptions, EpubWeightReport,
} from './types.js';
import type { BrailleResult, BraillePefResult } from '../braille/types.js';
import type { PefOptions } from '../braille/pef.js';
import { compileSessionSource, isSessionModule } from './wasm.js';
export type * from './types.js';

export type { ParagraphFace, ParagraphRequest } from './paragraph.js';

export const SESSION_PROTOCOL = 1;
const encoder = new TextEncoder();
const decoder = new TextDecoder('utf-8', { fatal: true });
const empty = new Uint8Array();

export class SessionError extends Error {
  constructor(public readonly code: string, message: string) {
    super(message);
    this.name = 'SessionError';
  }
}

function utf8(value: string) {
  // Unicode mode consumes a valid surrogate pair as one scalar.
  if (/[\uD800-\uDFFF]/u.test(value)) {
    throw new SessionError('invalid-position', 'unpaired UTF-16 surrogate');
  }
  return encoder.encode(value);
}

function checkABI(value: unknown): asserts value is SessionABI {
  const x = value as Partial<SessionABI> | undefined;
  if (typeof x?.memory?.buffer?.byteLength !== 'number' ||
      typeof x.px_version !== 'function' || typeof x.px_new !== 'function' ||
      typeof x.px_close !== 'function' || typeof x.px_prepare !== 'function' ||
      typeof x.px_call !== 'function' || typeof x.px_len !== 'function' ||
      typeof x.px_data !== 'function' || x.px_version() !== SESSION_PROTOCOL) {
    throw new SessionError('version', 'a Postext session ABI 1 module is required');
  }
}

// Keep one in-flight link per instance. A failed transfer must leave the
// editor operational and allow a fresh attempt.
const links = new WeakMap<SessionABI, Promise<void>>();

async function attach(api: SessionABI, source?: WebAssembly.Module | BufferSource): Promise<void> {
  if (!api.px_writers_linked) throw new SessionError('version', 'expected a split web engine');
  const module = source === undefined ? await (await import('../knuthPlass/wasm/source.js')).compileWriters()
    : await compileSessionSource(source);
  const imports = WebAssembly.Module.imports(module);
  // A stale or unrelated module must not change this instance's function table.
  const table = imports.find(i => i.kind === 'table');
  const prefix = table && /^px_[a-f0-9]{16}_/.exec(table.name)?.[0];
  if (!prefix || !imports.some(i => i.kind === 'memory')
      || imports.some(i => i.module !== 'primary' || !Object.hasOwn(api, i.name)
        || (i.kind === 'memory' ? i.name !== 'memory' : !i.name.startsWith(prefix)))) {
    throw new SessionError('version', 'the publication module does not match this engine');
  }
  await WebAssembly.instantiate(module, { primary: api as unknown as WebAssembly.Exports });
  api.px_writers_linked();
}

/** Reuse one instance per thread. Loading bytes, worker policy and URLs belong to the application. */
export class SessionLibrary {
  readonly #api: SessionABI;
  /** Supply a native add-on or the exports of an instantiated session WASM module. */
  constructor(exports: unknown) {
    checkABI(exports);
    this.#api = exports;
  }

  /** Share the instance already loaded by the installed package on this thread. */
  static async fromPackage(): Promise<SessionLibrary> {
    const { packagedLayout } = await import('../knuthPlass/wasm/target.js');
    if (!packagedLayout) throw new SessionError('unsupported', 'build the native package first');
    const { loadLayoutEngine } = await import('../knuthPlass/wasm/engine.js');
    return new SessionLibrary((await loadLayoutEngine()).instance.exports);
  }

  /** Load an engine supplied by the application, including in a Web Worker.
   *  Only use trusted builds. Interface checks cannot authenticate code.
   *  Never take the module from a manuscript or its resources. */
  static async fromWasm(source: BufferSource | WebAssembly.Module): Promise<SessionLibrary> {
    return SessionLibrary.fromModule(await compileSessionSource(source));
  }

  /** Instantiate a trusted engine compiled by the application. This entry
   * point never compiles bytes supplied in a message to a worker. */
  static async fromModule(module: WebAssembly.Module): Promise<SessionLibrary> {
    if (!(module instanceof WebAssembly.Module) || !isSessionModule(module)) {
      throw new SessionError('version', 'a self-contained Postext session module is required');
    }
    return new SessionLibrary((await WebAssembly.instantiate(module)).exports);
  }

  /** A new session starts with no document and no implicit font lookup. */
  session(): NativeSession {
    return new NativeSession(this.#api);
  }
}

/** One live document and its most recently committed layout. Call close() in a finally block. */
export class NativeSession {
  readonly #api: SessionABI;
  #handle: number;
  #revision = 0;
  #busy = false;

  constructor(exports: SessionABI) {
    checkABI(exports);
    this.#api = exports;
    this.#handle = exports.px_new() >>> 0;
    if (!this.#handle) throw new SessionError('limit', 'session handles exhausted');
  }

  get revision() { return this.#revision; }
  get closed() { return this.#handle === 0; }

  close() {
    if (this.#busy) throw new SessionError('busy', 'a session request is in progress');
    if (this.#handle) {
      this.#api.px_close(this.#handle);
      this.#handle = 0;
    }
  }

  /** Execute a protocol extension. Binary results are copied before the borrowed buffer expires. */
  request<T = unknown>(op: string, options: object = {}, payload: Uint8Array = empty): T {
    if (this.closed) throw new SessionError('closed', 'Postext session is closed');
    if (this.#busy) throw new SessionError('busy', 'a session request is in progress');
    this.#busy = true;
    try {
      const header = encoder.encode(JSON.stringify({ ...options, op, version: SESSION_PROTOCOL }));
      const api = this.#api;
      const id = this.#handle;
      // Growth may detach every existing view, including the source if the
      // caller has explicitly staged it in the module's own memory.
      const source = payload.buffer === api.memory.buffer ? new Uint8Array(payload) : payload;
      const size = header.byteLength + source.byteLength;
      if (size > 0xffffffff) throw new SessionError('limit', 'message exceeds the protocol length');
      const start = api.px_prepare(id, size) >>> 0;
      if (!start) throw new SessionError('limit', 'session could not reserve an input buffer');
      const input = new Uint8Array(api.memory.buffer, start, size);
      input.set(header);
      input.set(source, header.length);
      const status = api.px_call(id, header.length);
      if (status !== 0 && status !== 1 && status !== 2) throw new SessionError('invalid', 'invalid session or request buffer');
      const output = new Uint8Array(api.memory.buffer, api.px_data(id) >>> 0, api.px_len(id) >>> 0);
      if (status === 1) return output.slice() as T;
      const value = JSON.parse(decoder.decode(output));
      if (status === 2) throw new SessionError(value.code, value.message);
      if (op === 'compose' || op === 'edit' || op === 'open' || op === 'nextHtmlVersion' || op === 'placeInBook') this.#revision = value.revision;
      return value as T;
    } finally {
      this.#busy = false;
    }
  }

  capabilities() { return this.request<Capabilities>('capabilities'); }
  /** Family and literal names in the current edition's reference data. */
  citedNames() {
    return this.request<string[]>('citedNames');
  }
  /** Printed styles in first-use order, [] for a solutions directive alone,
   *  or null when the viewer needs no additional exercise styles. */
  printedExerciseStyles() {
    return this.request<{ styles: string[] | null }>('printedExerciseStyles').styles;
  }
  /** UTF-16 break positions. Pass script names to warm the word lists, also
   *  before a document is opened. Reuses this instance's layout dictionaries. */
  wordListBreaks(text: string, scripts?: readonly string[]) {
    return this.request<number[]>('wordListBreaks', { scripts }, encoder.encode(text));
  }
  /** Set standalone hyphenation rules without changing a composed book. */
  setHyphenationRules(settings: import('../hyphenation/ruleOptions.js').HyphenationRules & { limits?: import('../types.js').HyphenationLimits }) {
    this.request('setHyphenationRules', { settings });
  }
  /** Insert discretionary breaks using the engine's bundled dictionary. */
  hyphenate(text: string, locale: string, dictionaryOnly = false) {
    return this.request<string>('hyphenate', { locale, dictionaryOnly }, encoder.encode(text));
  }
  /** Whether to set a line of design text using character cells. */
  usesCjkCells(text: string, vertical = false) {
    return this.request<boolean>('usesCjkCells', { vertical }, encoder.encode(text));
  }
  /** Set independent plain text or styled spans using this worker's faces. */
  measureParagraph(input: import('./paragraph.js').ParagraphRequest) {
    return this.request<import('../measure/types.js').MeasuredBlock>('measureParagraph', input);
  }
  /** Validate and retain a PVDT v1 archive independently of the current composition. */
  openCompact(bytes: Uint8Array) { return this.request<CompactInfo>('openCompact', {}, bytes); }
  compactInfo(archive: number) { return this.request<CompactInfo>('compactInfo', { archive }); }
  /** One PVDT-encoded page value, with indexes into this archive. */
  compactPage(page: number, archive: number) {
    return this.request<Uint8Array>('compactPage', { page, archive });
  }
  /** One PVDT-encoded block value. */
  compactBlock(block: number, archive: number) {
    return this.request<Uint8Array>('compactBlock', { block, archive });
  }
  /** One PVDT-encoded top-level value, including extension fields. */
  compactField(field: string, archive: number) {
    return this.request<Uint8Array>('compactField', { field, archive });
  }
  /** Reconstruct the complete archive with a fresh checksum. */
  compactDocument(archive: number) { return this.request<Uint8Array>('compactDocument', { archive }); }
  closeCompact(archive: number) { this.request<null>('closeCompact', { archive }); }
  /** The composed book as the document tree of 1.x, in a PVDT v1 frame.
   *  `nativeDocument` of `postext` makes a `VDTDocument` of it. */
  documentTree() { return this.request<Uint8Array>('documentTree', { revision: this.#revision }); }
  /** A one-page document frame. Check capabilities().pageDocument before
   *  using this against an independently supplied module. */
  pageDocument(page: number) {
    if (!this.capabilities().pageDocument) throw new Error('This engine cannot select one document page');
    return this.request<Uint8Array>('documentTree', { page, revision: this.#revision });
  }
  /** That tree with the number of each page that is as the reading of the
   *  revision `since` left it, in the place of the page. `moves` has what
   *  the edits since moved in the source. Without a reading of `since`, or
   *  for a wider edit, the whole tree. Check capabilities().treeChanges. */
  treeChanges(since?: number) { return this.request<Uint8Array>('treeChanges', { since, revision: this.#revision }); }
  /** One page of that tree, in a PVDT v1 frame. */
  pageTree(page: number) { return this.request<Uint8Array>('pageTree', { page, revision: this.#revision }); }
  registerFont(bytes: Uint8Array, face: FontOptions = {}) { return this.request<number>('font', face, bytes); }
  /** Use only when the supplied module includes the bundled-fonts feature. */
  bundledFonts() { return this.request<number>('bundledFonts'); }

  #checkVersions(options: OpenOptions) {
    if (options.idmlConditions !== undefined && !this.capabilities().idmlConditions) {
      throw new Error('This engine cannot select IDML conditional text');
    }
    if (options.htmlVersions !== undefined && !this.capabilities().htmlVersions) {
      throw new Error('This engine cannot publish a sequence of HTML versions');
    }
  }

  open(input: string | Uint8Array, options: OpenOptions & {name?: string; kind?: 'markdown' | 'bundle'} = {}) {
    this.#checkVersions(options);
    return this.request<DocumentInfo>('open', options, typeof input === 'string' ? utf8(input) : input);
  }

  /** Place a diagram in a slot of `width` pixels without replacing the open document. */
  diagramPreview(resource: object, width: number, fit = true) {
    return this.request<import('../vdt.js').VDTResourceScore>('diagramPreview',
      { width, fit, revision: this.#revision }, utf8(JSON.stringify(resource)));
  }

  /** Inspect a delivery without opening its stories or changing the active document. */
  idmlMembers(input: Uint8Array) { return this.request<IdmlMembers>('idmlMembers', {}, input); }

  /** Open the converted book directly. Stage authorized links/name and fonts/name pairs only. */
  openIdml(input: Uint8Array, options: IdmlOpenOptions = {},
           files: Iterable<readonly [string, Uint8Array]> = []) {
    this.#checkVersions(options);
    for (const [name, data] of files) this.request('file', { name }, data);
    return this.request<IdmlDocumentInfo>('open', { ...options, kind: 'idml' }, input);
  }

  /** Virtual project with an explicit preset.json, chapters, fonts and other assets. */
  openProject(files: Iterable<readonly [string, Uint8Array]>, options: OpenOptions = {}) {
    this.#checkVersions(options);
    for (const [name, data] of files) this.request('file', { name }, data);
    return this.request<DocumentInfo>('open', { ...options, kind: 'project' });
  }

  /** Close the document and keep the registered fonts, to open another one. */
  closeDocument() { this.request<null>('closeDocument'); }

  /** Retain the current snapshot and open the next requested HTML
   *  version. Compose it before continuing or exporting. */
  nextHtmlVersion() {
    return this.request<{ name: string; revision: number }>('nextHtmlVersion', { revision: this.#revision });
  }

  compose() { return this.request<Summary>('compose'); }
  /** Give the open document another `start` of its manifest and another
   *  `book.json`, whole: what is left out is taken away. `composed` is
   *  false when it prints the same. Check capabilities().placeInBook. */
  placeInBook(start?: object, book?: Uint8Array) {
    return this.request<Summary & { composed: boolean }>('placeInBook', { start, revision: this.#revision }, book);
  }
  summary() { return this.request<Summary>('summary'); }
  fonts() { return this.request<SessionFont[]>('fonts'); }
  spread(spread: number) {
    return this.request<{left: number | null; right: number | null}>('spread', { spread });
  }
  block(chapter: number, block: number) { return this.request<SourceBlock>('block', { chapter, block }); }
  /** Request a destination's physical fragment when capabilities().referencePlacement is set. */
  target(key: string, placement = false) {
    return this.request<ReferenceTarget | null>('target', placement ? { key, placement } : { key });
  }
  page(page: number, glyphs = false, designs = false) {
    return this.request<Page>('page', designs ? { page, glyphs, designs, revision: this.revision } : { page, glyphs });
  }
  /** Read an opener or designed row without transferring body text. Check capabilities().pageDesigns. */
  pageDesign(page: number, glyphs = false, revision = this.revision) {
    return this.request<PageDesign>('pageDesign', { page, glyphs, revision });
  }
  /** Inspect a candidate configuration and metadata, or the current composed edition. */
  contentInConfig(config?: object, metadata?: object) {
    if (config === undefined && metadata !== undefined) throw new SessionError('configuration', 'metadata requires a configuration');
    return this.request<ContentInConfig[]>('contentInConfig', config === undefined ? { revision: this.revision }
      : metadata === undefined ? { config } : { config, metadata });
  }
  /** A placed or deferred module by effective name. Check capabilities().composedModules. */
  module(page: number, name: string, revision?: number) {
    return this.request<ComposedModule | null>('module', { page, name, revision });
  }
  /** Test one named frame's label or title at a physical page point. Check capabilities().frameText. */
  frameTextAt(page: number, name: string, x: number, y: number, revision?: number) {
    return this.request<FrameTextHit | null>('frameTextAt', { page, name, x, y, revision });
  }
  /** Read an opening without loading its page. Check capabilities().paragraphOpenings. */
  opening(page: number, fragment: number, revision?: number) {
    return this.request<ParagraphOpening | null>('opening', { page, fragment, revision });
  }
  /** Read one video in poster coordinates. Check capabilities().videoArtwork. */
  video(page: number, fragment: number, revision = this.revision) {
    return this.request<Video | null>('video', { page, fragment, revision });
  }
  fragment(page: number, fragment: number, glyphs = false) {
    return this.request<Fragment>('fragment', { page, fragment, glyphs });
  }
  line(page: number, fragment: number, line: number, glyphs = false) {
    return this.request<Line>('line', { page, fragment, line, glyphs });
  }
  /** Read one line's positioned pronunciations. Check capabilities().rubyReadings. */
  readings(page: number, fragment: number, line: number, revision = this.revision) {
    return this.request<RubyReading[]>('readings', { page, fragment, line, revision });
  }
  /** Read aligned fields in logical order. Check capabilities().tabStops. */
  tabs(page: number, fragment: number, line: number, revision = this.revision) {
    return this.request<TabPlacement[]>('tabs', { page, fragment, line, revision });
  }
  /** Read the MathML for one retained equation. Pass the page revision to reject a stale address. */
  equation(page: number, fragment: number, line: number, run: number, revision = this.revision) {
    return this.request<Equation & {mathml: string}>('equation', { page, fragment, line, run, revision });
  }
  carets(page: number, fragment: number, line: number) {
    return this.request<Caret[]>('carets', { page, fragment, line });
  }
  annotation(chapter: number, block: number, annotation: number, fromPage?: number, toPage?: number) {
    return this.request<Highlight[]>('annotation', { chapter, block, annotation, fromPage, toPage });
  }
  hit(page: number, x: number, y: number) { return this.request<Hit | null>('hit', { page, x, y }); }
  /** Click within a text block. Use nearest for free dragging beyond its edge. */
  caretAt(page: number, x: number, y: number, revision = this.revision) {
    return this.request<Caret | null>('caretAt', { page, x, y, revision });
  }
  nearest(page: number, x: number, y: number) { return this.request<Caret | null>('nearest', { page, x, y }); }
  offset(position: Position) { return this.request<Offset>('offset', position); }
  caret(position: Position, affinity: Affinity = 'downstream') {
    return this.request<Caret | null>('caret', { ...position, affinity });
  }
  move(position: Position, motion: Motion, affinity: Affinity = 'downstream', goal?: number) {
    return this.request<{caret: Caret; goal: number | null} | null>('move', { ...position, motion, affinity, goal });
  }
  select(selections: ReadonlyArray<{anchor: Position; focus: Position}>, fromPage?: number, toPage?: number) {
    return this.request<Highlight[]>('select', { selections, fromPage, toPage });
  }

  /** Predict an edit without committing. Request local glyphs when capabilities().previewGlyphs. */
  preview({ text, unit = 'utf16', revision = this.revision, ...rest }: Edit, glyphs = false) {
    const fields = glyphs ? { ...rest, unit, revision, glyphs } : { ...rest, unit, revision };
    return this.request<Preview | null>('preview', fields, utf8(text));
  }
  /** Commit one replacement. Validation failures retain the previous revision. */
  edit({ text, unit = 'utf16', revision = this.revision, ...rest }: Edit) {
    return this.request<Update>('edit', { ...rest, unit, revision }, utf8(text));
  }
  /** Read original UTF-8 bytes from one chapter. Optional bounds use byte offsets. */
  source(chapter: number, start?: number, end?: number) {
    return this.request<Uint8Array>('source', { chapter, start, end });
  }
  bundle() { return this.request<Uint8Array>('bundle'); }
  /** Check a settings object without a document, or read the current edition's
   * cached findings after open(). This does not compose or change the session. */
  unknownConfigKeys(config?: object) {
    return this.request<UnknownConfigKey[]>('unknownConfigKeys', config === undefined ? { revision: this.revision } : { config });
  }
  diagnostics() { return this.request<Diagnostic[]>('diagnostics'); }
  /** Faults between the lines of a paragraph. Check capabilities().textNotices. */
  lineNotices(revision = this.revision) {
    return this.request<LineNotice[]>('lineNotices', { revision });
  }
  /** Names that the book does not have, and notes and captions out of place. Check capabilities().textNotices. */
  nameNotices(revision = this.revision) {
    return this.request<NameNotice[]>('nameNotices', { revision });
  }
  /** Converted forms and marks of listings without their item. Check capabilities().textNotices. */
  writtenNotices(revision = this.revision) {
    return this.request<WrittenNotice[]>('writtenNotices', { revision });
  }
  /** Groups of the contents parted between columns. Check capabilities().textNotices. */
  contentsNotices(revision = this.revision) {
    return this.request<ContentsNotice[]>('contentsNotices', { revision });
  }
  /** Settings that the layout reads in another way. Check capabilities().textNotices. */
  settingNotices(revision = this.revision) {
    return this.request<SettingNotice[]>('settingNotices', { revision });
  }
  /** Inspect literal fences and embeds in source order. Check capabilities().markupNotices. */
  markupNotices(revision = this.revision) {
    return this.request<MarkupNotice[]>('markupNotices', { revision });
  }
  /** Source and placement warnings for column groups. Check capabilities().columnGroups. */
  columnNotices(revision = this.revision) {
    return this.request<ColumnNotice[]>('columnNotices', { revision });
  }
  /** Pictures of designs whose nine-slice insets do not fit. Check capabilities().sliceNotices. */
  sliceNotices(revision = this.revision) {
    return this.request<SliceNotice[]>('sliceNotices', { revision });
  }
  /** Composed pages without a folio or a running head their siblings draw. Check capabilities().furnitureNotices. */
  furnitureNotices(revision = this.revision) {
    return this.request<FurnitureNotice[]>('furnitureNotices', { revision });
  }
  /** Overlaps on composed pages, with the changes that clear them. Check capabilities().overlapNotices. */
  overlapNotices(revision = this.revision) {
    return this.request<OverlapNotice[]>('overlapNotices', { revision });
  }
  /** Markdown conversions and empty captions in this revision. Check capabilities().contentNotices. */
  contentNotices(revision = this.revision) {
    return this.request<ContentNotice[]>('contentNotices', { revision });
  }
  /** Review the retained revision without reading the media files. Check capabilities().mediaNotices. */
  mediaNotices(revision = this.revision) {
    return this.request<MediaNotice[]>('mediaNotices', { revision });
  }
  /** One zero-based finding or null past the end. Check capabilities().wordDivisions. */
  diagnostic(index: number, revision = this.revision) {
    return this.request<IndexedDiagnostic | null>('diagnostic', { index, revision });
  }
  /** Check the pages in this revision, with no transfer of the page tree.
   *  For CMYK, supply the project file for the same ICC profile as the PDF. */
  printChecks(scope: PrintCheckScope, profileFile?: string) {
    if (!this.capabilities().printChecks) throw new Error('This engine cannot check printed pages');
    return this.request<PrintChecks>('printChecks', { scope, profileFile });
  }
  /** Content review is optional. Only print checks affect the critical flag. */
  preflight(options: {includeContent?: boolean} = {}) {
    return this.request<{
      critical: boolean; issues: object[]; images: object[]; diagnostics: Diagnostic[]; content?: Diagnostic[];
    }>('preflight', options);
  }
  review() {
    return this.request<{revision:number; contrast:{enabled:boolean; unknown:number; issues:object[]};
      references:object[]; readingOrder:object[]}>('review');
  }
  /** Findings from the most recent successful export of this revision. */
  exportDiagnostics() { return this.request<Diagnostic[]>('exportDiagnostics'); }
  /** The written EPUB's report. Null before export or after a different
   *  publication. A failed export keeps the last successful result. */
  epubReport() { return this.request<EpubWeightReport | null>('epubReport'); }
  /** Sidecars belong to the last successful export and expire on edit. */
  companions() { return this.request<Companion[]>('companions'); }
  companion(index: number) { return this.request<Uint8Array>('companion', { index }); }
  /** Make synchronous export() available to every document on this engine.
   *  An offline host can provide trusted writer bytes or a compiled module
   *  from the same build. Omit the argument to use the packaged writer. */
  async loadWriters(source?: WebAssembly.Module | BufferSource): Promise<void> {
    const available = this.capabilities();
    if (!available.writersPending) {
      if (!available.formats.length) throw new SessionError('unsupported', 'session built without publication');
      return;
    }
    const api = this.#api;
    let pending = links.get(api);
    if (!pending) {
      pending = attach(api, source).finally(() => links.delete(api));
      links.set(api, pending);
    }
    await pending;
  }
  /** Translate the open manuscript. Requesting PEF returns XML and the page count instead of rows and BRF. */
  braillePages(options: BraillePageOptions & { pef: PefOptions }): BraillePefResult;
  braillePages(options?: BraillePageOptions & { pef?: undefined }): BrailleResult;
  braillePages(options: BraillePageOptions & { pef?: PefOptions } = {}) {
    return this.request<BrailleResult | BraillePefResult>('braillePages', options);
  }
  export(format: Format, options: ExportOptions = {}) {
    if (options.html && !this.capabilities().htmlVersions) {
      throw new Error('This engine cannot configure HTML output');
    }
    if (options.scorm && !this.capabilities().courseOptions) {
      throw new Error('This engine cannot preserve the selected SCORM organization');
    }
    if (options.epub?.cover !== undefined) {
      const { cover, ...epub } = options.epub;
      if (!this.capabilities().epubCoverData) throw new Error('This engine cannot accept a cover after layout');
      return this.request<Uint8Array>('export', { ...options, format, epub: { ...epub, coverData: true } }, cover);
    }
    return this.request<Uint8Array>('export', { ...options, format });
  }
}
