// A document laid out by the native engine from what `buildDocument` takes
// (#2725). A layout keeps its session: the fonts stay registered, and a
// new state of the document it holds is sent as an edit of its text.
import { CONFIG_VERSION } from '../bundle/configVersion/rules.js';
import { documentLanguageOf } from '../hyphenation/locale.js';
import { chapterConfig } from '../defaults/chapterStyles.js';
import { resolveDebugConfig } from '../defaults/output/debug.js';
import { numberingConfigOf } from '../defaults/resources/numberingScope.js';
import { renderScore } from '../music/engine.js';
import { contentHasScore, type ScoreFormat, type ScoreRenderOptions } from '../music/types.js';
import type { FontFaceLike } from '../fonts/faces.js';
import { knownConfigFingerprint, validateConfigCache } from '../pipeline/config.js';
import { chapterRuns } from '../pipeline/build/bookChapters.js';
import { layOutChapterRuns } from '../pipeline/build/chapterRuns.js';
import { SessionError, type FontOptions, type NativeSession, type SessionLibrary } from '../session/index.js';
import type { PostextConfig, PostextContent } from '../types.js';
import type { ResolvedConfig, VDTDocument } from './document.js';
import { bookContextOf, documentSettings, settingsWith } from './nativeContext.js';
import { documentOfChanges, documentOfTree } from './nativeTree.js';

/** The chapter of a document in its project. */
const CHAPTER = 'document.md';

/** A document as the native engine left it. */
export interface NativeBuild {
  /** The document tree, as `NativeSession.documentTree()` gives it. */
  tree: Uint8Array;
  /** The settings resolved, which the tree does not carry. */
  config: ResolvedConfig;
  /** The tree has only the pages that changed since the build before
   *  with `changes`: read it with `documentOfChanges`. */
  partial?: boolean;
  /** How much of the document an edit laid out again. Absent when the
   *  document was opened anew. */
  reflow?: 'unchanged' | 'paragraph' | 'region' | 'publication';
  /** Families without a file, set in another registered face. */
  missingFonts: string[];
  /** The faces that the engine had, for `documentOfTree`. None when the
   *  document asks for no word of them. */
  faces: readonly FontFaceLike[];
}

export { nativeObstacle } from './nativeContext.js';

const checked = new WeakMap<SessionLibrary, ReturnType<NativeSession['capabilities']>>();

/** Capabilities belong to the module and stay the same between documents. */
export function layoutAbilities(library: SessionLibrary, open?: NativeSession) {
  const known = checked.get(library);
  if (known) return known;
  const session = open ?? library.session();
  try {
    const has = session.capabilities();
    checked.set(library, has);
    return has;
  } finally {
    if (!open) session.close();
  }
}

/** What a module needs to lay chapters out as this package asks, and this
 *  one lacks when it was built from older sources. */
export function missingAbilities(library: SessionLibrary): string[] {
  const has = layoutAbilities(library);
  return (['treeChanges', 'closeDocument', 'fontMatching', 'fontRanges', 'bookContext', 'placeInBook'] as const).filter((ability) => !has[ability]);
}

/** What `after` puts in the place of a part of `before`. The ends lie
 *  between characters: a surrogate pair is replaced whole. */
export function textEdit(before: string, after: string): { start: number; end: number; text: string } | undefined {
  if (before === after) return undefined;
  const most = Math.min(before.length, after.length);
  let start = 0;
  while (start < most && before.charCodeAt(start) === after.charCodeAt(start)) start++;
  if (start > 0 && isHigh(before.charCodeAt(start - 1))) start--;
  let tail = 0;
  while (tail < most - start && before.charCodeAt(before.length - 1 - tail) === after.charCodeAt(after.length - 1 - tail)) tail++;
  if (tail > 0 && isLow(before.charCodeAt(before.length - tail))) tail--;
  return { start, end: before.length - tail, text: after.slice(start, after.length - tail) };
}

const isHigh = (unit: number): boolean => unit >= 0xd800 && unit < 0xdc00;
const isLow = (unit: number): boolean => unit >= 0xdc00 && unit < 0xe000;

/** A score that waits for its notes, as the session describes it. */
interface WantedScore {
  format: ScoreFormat;
  source: string;
  width: number;
  staffSize: number;
  musicFont: ScoreRenderOptions['font'];
  textFont: string;
  spacing: number;
  barNumbers: ScoreRenderOptions['barNumbers'];
}

/** The systems of `score`, or nothing when its notation does not load: it
 *  keeps its blank room. */
function engraved(score: WantedScore): object[] {
  const { format, source, width, staffSize } = score;
  const render = renderScore(source, format, width, {
    staffSizePx: staffSize, font: score.musicFont, textFont: score.textFont, spacing: score.spacing, barNumbers: score.barNumbers,
    // Each system is a picture of its own: the layout puts them apart.
    systemSpacing: 0,
  });
  if (render.systems.length === 0) return [];
  const systems = render.systems.map((s) => ({ width: s.widthPx, height: s.heightPx, svg: s.svg }));
  return [{ format, source, width, staffSize, systems, title: render.title, composer: render.composer }];
}

const encoder = new TextEncoder();

// Hold the input values read by Rust, independently of the caller's
// mutable content and settings. The Rust session owns the measurements.
// Never keep an old manifest (or its resources) alive across sessions.
interface ReadInput {
  markdown: string;
  editing: boolean;
  incoming: boolean;
  metadata: string | undefined;
  config: string;
  resources: PostextContent['resources'];
  files: string;
  start: string | undefined;
  book: string | undefined;
}

const donor = (i: number) => `chapters/jump-${i}.md`;

function manifestOf(content: PostextContent, config: PostextConfig | undefined, input: ReadInput): string {
  const donors = content.continuation?.jumps?.length ?? 0;
  const start = donors ? { ...content.continuation, jumps: undefined } : content.continuation;
  const text = JSON.stringify({
    id: 'document', name: 'Document', version: 2, locale: documentLanguageOf(config) ?? 'en', configVersion: CONFIG_VERSION,
    chapters: [{ file: CHAPTER, title: '' }, ...Array.from({ length: donors }, (_, i) => ({ file: donor(i), title: '' }))],
  }).slice(0, -1);
  return `${text},"config":${input.config},"resources":${input.files}${start ? `,"start":${JSON.stringify(start)}` : ''}}`;
}

/** One document at a time in a native session, with its fonts. Close it
 *  when it is no longer used. */
export class NativeLayout {
  readonly #library: SessionLibrary;
  readonly #defaults: boolean;
  #registered: readonly FontFaceLike[] = [];
  #faces: readonly FontFaceLike[] = [];
  #session: NativeSession;
  #reflow: NativeBuild['reflow'];
  #changedBlock: number | undefined;

  /** Extent of the last successful document read on this session. */
  get reflow(): NativeBuild['reflow'] { return this.#reflow; }
  /** Exact logical block when Rust replaced an isolated paragraph. */
  get changedBlock(): number | undefined { return this.#reflow === 'paragraph' ? this.#changedBlock : undefined; }
  #held: ReadInput | undefined;

  /** The revision of the last reading of the tree with its changes. */
  #read: number | undefined;
  /** The document of the last call of `document`. */
  #shown: VDTDocument | undefined;

  constructor(library: SessionLibrary, options: { bundledFonts?: boolean } = {}) {
    this.#library = library;
    this.#defaults = options.bundledFonts === true;
    this.#session = library.session();
  }

  /** The session, for what a build does not give: caret geometry, exports. */
  get session(): NativeSession { return this.#session; }

  /** Register a face: a TrueType, OpenType, WOFF or WOFF2 file. The next
   *  build opens its document anew. `weight`: the weights it has, as CSS
   *  writes them, when it has more than the one it is registered with. */
  registerFont(bytes: Uint8Array, face: FontOptions, weight = String(face.weight ?? 400)): void {
    this.#leave();
    this.#session.registerFont(bytes, face);
    if (face.family) this.#registered = [...this.#registered, { family: face.family, weight, style: face.italic ? 'italic' : 'normal', status: 'loaded' }];
  }

  /** Forget every face. */
  clearFonts(): void {
    this.close();
    this.#registered = this.#faces = [];
    this.#session = this.#library.session();
  }

  /** Lay `content` out. Throws a `SessionError` for a document or font
   *  that the engine refuses. See {@link nativeObstacle} first. With
   *  `changes`, the tree of a document that the last build with `changes`
   *  gave has only the pages that changed (`NativeBuild.partial`). */
  build(content: PostextContent, config?: PostextConfig, options: { changes?: boolean } = {}): NativeBuild {
    const held = this.#held;
    // Of a build that does not end nothing is held.
    this.#held = undefined;
    validateConfigCache(config);
    const input: ReadInput = {
      markdown: content.markdown, editing: !!content.editing, incoming: !!content.continuation?.jumps?.length,
      config: (config && knownConfigFingerprint(config)) ?? JSON.stringify(config ?? {}),
      metadata: content.metadata && JSON.stringify(content.metadata),
      // A tape has a fixed resource set during typing. Standalone cache
      // callers can edit a resource in place between measurements.
      resources: content.resources,
      files: options.changes && held && held.resources === content.resources ? held.files : JSON.stringify(content.resources ?? []),
      start: content.continuation && JSON.stringify(content.continuation),
      book: bookContextOf(content, config),
    };
    let reflow: NativeBuild['reflow'];
    if (held && !held.incoming && !input.incoming && held.editing === input.editing
      && held.config === input.config && held.files === input.files && held.metadata === input.metadata) {
      reflow = this.#edit(held.markdown, input.markdown);
      if (reflow !== undefined && (held.start !== input.start || held.book !== input.book)) {
        reflow = this.#place(content, input.book, reflow);
      }
    }
    if (reflow === undefined) {
      this.#open(content, config, input);
      this.#session.compose();
      this.#faces = this.#registered;
      if (this.#defaults) {
        // Include the defaults actually built into the module. Preserve
        // CSS weight ranges provided for the host's variable faces.
        const families = new Set(this.#faces.map(f => f.family));
        const defaults = this.#session.fonts().filter(f => !families.has(f.family));
        this.#faces = [...this.#faces, ...defaults.map(f => ({
          family: f.family, weight: String(f.weight), style: f.italic ? 'italic' : 'normal', status: 'loaded',
        }))];
      }
    }
    if (contentHasScore(content)) this.#engrave();
    this.#held = input;
    const missing = this.#session.diagnostics().flatMap((d) => {
      const family = d.code === 'font-substitution' ? d.details?.family : undefined;
      return typeof family === 'string' ? [family] : [];
    });
    // The first reading, which later ones are told against, is whole.
    const since = reflow === undefined ? undefined : this.#read;
    const tree = options.changes ? this.#session.treeChanges(since) : this.#session.documentTree();
    if (options.changes) {
      this.#read = this.#session.revision;
      this.#shown = undefined;
    }
    return {
      tree, config: documentSettings(this.#session, content, config), ...(options.changes && since !== undefined ? { partial: true } : {}),
      ...(reflow ? { reflow } : {}), missingFonts: [...new Set(missing)], faces: resolveDebugConfig(config?.debug).warnings.missingFont ? this.#faces : [],
    };
  }

  /** {@link build}, as the document that the renderers take. The next call
   *  uses the pages of the document before that did not change. */
  document(content: PostextContent, config?: PostextConfig): VDTDocument {
    const shown = this.#shown;
    if (!shown) this.reread();
    const { tree, config: resolved, partial, faces, reflow } = this.build(content, config, { changes: true });
    const doc = shown && partial ? documentOfChanges(tree, shown, resolved, faces, true) : documentOfTree(tree, resolved, faces);
    this.#shown = doc;
    this.#reflow = reflow;
    return doc;
  }

  /** A whole book in one document (`content.chapters`) whose chapters have
   *  more than one style: each run of one style is a document, and they are
   *  joined as `buildDocument` joins them. Nothing for any other content,
   *  which `build` takes. */
  book(content: PostextContent, given?: PostextConfig): { doc: VDTDocument; missingFonts: string[] } | undefined {
    if (!given?.chapterStyles?.length || !content.chapters?.length) return undefined;
    const config = numberingConfigOf(given, content.markdown, content.metadata, content.continuation);
    const runs = chapterRuns(content.markdown, content.chapters, config, content.continuation);
    if (runs.length < 2) return undefined;
    const missing = new Set<string>();
    // Each style over the settings of the book, whose own styles are then
    // empty: the engine would take the one that the text names.
    const chapterStyles = config.chapterStyles!.map(({ id }) => ({ id, config: {} }));
    const styled = new Map(runs.map(({ style }) => [chapterConfig(config, style), { ...chapterConfig(config, style), chapterStyles }]));
    const doc = layOutChapterRuns(content, config, runs, (part, own) => {
      const { tree, missingFonts, faces } = this.build(part, styled.get(own));
      for (const family of missingFonts) missing.add(family);
      return documentOfTree(tree, settingsWith(this.#session, part, own), faces);
    });
    return { doc, missingFonts: [...missing] };
  }

  /** The reader of the changes lost its document: the next reading is
   *  whole. */
  reread(): void {
    this.#read = undefined;
  }

  close(): void {
    this.#held = undefined;
    this.#session.close();
  }

  #leave(): void {
    this.#session.closeDocument();
    this.#held = this.#read = this.#shown = undefined;
  }

  /** Draw the scores that wait for it. One drawn may move another to a
   *  place of another width. */
  #engrave(): void {
    for (let round = 0; round < 3; round++) {
      const scores = this.#session.request<WantedScore[]>('scores').flatMap(engraved);
      if (scores.length === 0) return;
      this.#session.request('engrave', { scores });
      this.#session.compose();
    }
  }

  /** Send the new text as an edit, unless most of it is new. */
  #edit(before: string, after: string): NativeBuild['reflow'] {
    const edit = textEdit(before, after);
    if (!edit) return 'unchanged';
    if (Math.max(edit.end - edit.start, edit.text.length) * 2 > before.length) return undefined;
    try {
      const update = this.#session.edit({ chapter: 0, ...edit });
      this.#changedBlock = update.damage[0]?.block?.[1];
      return update.reflow;
    } catch (err) {
      if (err instanceof SessionError) return undefined;
      throw err;
    }
  }

  /** Put the open document where its book has it now. */
  #place(content: PostextContent, book: string | undefined, reflow: NonNullable<NativeBuild['reflow']>): NativeBuild['reflow'] {
    try {
      const { composed } = this.#session.placeInBook(content.continuation, book === undefined ? undefined : encoder.encode(book));
      return composed ? 'publication' : reflow;
    } catch (err) {
      // What is not an answer of the engine is for the caller.
      if (err instanceof SessionError) return undefined;
      throw err;
    }
  }

  #open(content: PostextContent, config: PostextConfig | undefined, input: ReadInput): void {
    const { book } = input;
    if (this.#defaults && !layoutAbilities(this.#library, this.#session).bundledFallbacks) {
      throw new Error('the module does not support bundled font fallbacks');
    }
    if (content.editing && !layoutAbilities(this.#library, this.#session).editingLayout) {
      throw new Error('the module does not support the editing layout');
    }
    // A failed build may have left a document that nothing holds.
    this.#leave();
    this.#session.openProject(
      [
        ['preset.json', encoder.encode(manifestOf(content, config, input))],
        [CHAPTER, encoder.encode(content.markdown)],
        ...(content.continuation?.jumps ?? []).map((j, i) => {
          if (!j.native) throw new Error('the incoming story has no source fence');
          return [donor(i), encoder.encode(j.native.source)] as const;
        }),
        ...(book === undefined ? [] : [['book.json', encoder.encode(book)] as const]),
      ],
      { fontMatching: 'css', ...(this.#defaults ? { bundledFallbacks: true } : {}),
        ...(this.#defaults && layoutAbilities(this.#library, this.#session).requestedFonts
          ? { fontFallback: 'requested' } : {}),
        ...(content.editing ? { editing: true } : {}),
        ...(content.metadata ? { metadata: content.metadata } : {}) },
    );
  }
}
