// A document laid out by the native engine from what `buildDocument` takes
// (#2725). A layout keeps its session: the fonts stay registered, and a
// new state of the document it holds is sent as an edit of its text.
import { CONFIG_VERSION } from '../bundle/configVersion/rules.js';
import { documentLanguageOf } from '../hyphenation/locale.js';
import { isMusicReady, renderScore } from '../music/engine.js';
import { contentHasScore, type ScoreFormat, type ScoreRenderOptions } from '../music/types.js';
import { resolveAllConfig } from '../pipeline/config.js';
import type { FontOptions, NativeSession, SessionLibrary } from '../session/index.js';
import type { PostextConfig, PostextContent } from '../types.js';
import type { ResolvedConfig, VDTDocument } from './document.js';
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
}

/** The documents that the native engine does not lay out from here yet,
 *  with what each one needs. Nothing for a document it takes. */
export function nativeObstacle(content: PostextContent, config?: PostextConfig): string | undefined {
  // What a chapter takes from the rest of its book.
  for (const key of ['continuation', 'outline', 'citations', 'laterPageIds', 'chapters'] as const) {
    if (content[key] !== undefined) return key;
  }
  if (content.editing) return 'editing';
  if (config?.fontVariations?.length) return 'fontVariations';
  // The session asks for the notes, which `initMusicEngine` draws.
  return contentHasScore(content) && !isMusicReady() ? 'scores' : undefined;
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

function same(a: unknown, b: unknown): boolean {
  return a === b || JSON.stringify(a) === JSON.stringify(b);
}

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

/** One document at a time in a native session, with its fonts. Close it
 *  when it is no longer used. */
export class NativeLayout {
  readonly #library: SessionLibrary;
  #session: NativeSession;
  #held: { content: PostextContent; config: PostextConfig | undefined; resolved: ResolvedConfig } | undefined;

  /** The revision of the last reading of the tree with its changes. */
  #read: number | undefined;
  /** The document of the last call of `document`. */
  #shown: VDTDocument | undefined;

  constructor(library: SessionLibrary) {
    this.#library = library;
    this.#session = library.session();
  }

  /** The session, for what a build does not give: caret geometry, exports. */
  get session(): NativeSession { return this.#session; }

  /** Register a face: a TrueType, OpenType, WOFF or WOFF2 file. The next
   *  build opens its document anew. */
  registerFont(bytes: Uint8Array, face: FontOptions): void {
    this.#leave();
    this.#session.registerFont(bytes, face);
  }

  /** Forget every face. */
  clearFonts(): void {
    this.close();
    this.#session = this.#library.session();
  }

  /** Lay `content` out. Throws a `SessionError` for a document or font
   *  that the engine refuses. See {@link nativeObstacle} first. With
   *  `changes`, the tree of a document that the last build with `changes`
   *  gave has only the pages that changed (`NativeBuild.partial`). */
  build(content: PostextContent, config?: PostextConfig, options: { changes?: boolean } = {}): NativeBuild {
    const held = this.#held;
    let reflow: NativeBuild['reflow'];
    if (held && same(held.config, config) && same(held.content.resources, content.resources) && same(held.content.metadata, content.metadata)) {
      reflow = this.#edit(held.content.markdown, content.markdown);
    }
    let resolved = held?.resolved;
    if (reflow === undefined) {
      resolved = this.#open(content, config);
      this.#session.compose();
    }
    if (contentHasScore(content)) this.#engrave();
    this.#held = { content, config, resolved: resolved! };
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
      tree, config: resolved!, ...(options.changes && since !== undefined ? { partial: true } : {}),
      ...(reflow ? { reflow } : {}), missingFonts: [...new Set(missing)],
    };
  }

  /** {@link build}, as the document that the renderers take. The next call
   *  uses the pages of the document before that did not change. */
  document(content: PostextContent, config?: PostextConfig): VDTDocument {
    const shown = this.#shown;
    if (!shown) this.reread();
    const { tree, config: resolved, partial } = this.build(content, config, { changes: true });
    const doc = shown && partial ? documentOfChanges(tree, shown, resolved) : documentOfTree(tree, resolved);
    this.#shown = doc;
    return doc;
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
      return this.#session.edit({ chapter: 0, ...edit }).reflow;
    } catch {
      return undefined;
    }
  }

  #open(content: PostextContent, config: PostextConfig | undefined): ResolvedConfig {
    // A failed build may have left a document that nothing holds.
    this.#leave();
    const encoder = new TextEncoder();
    const preset = {
      id: 'document', name: 'Document', version: 2, locale: documentLanguageOf(config) ?? 'en', configVersion: CONFIG_VERSION,
      chapters: [{ file: CHAPTER, title: '' }], config: config ?? {}, resources: content.resources ?? [],
    };
    this.#session.openProject(
      [['preset.json', encoder.encode(JSON.stringify(preset))], [CHAPTER, encoder.encode(content.markdown)]],
      { fontMatching: 'css', ...(content.metadata ? { metadata: content.metadata } : {}) },
    );
    return resolveAllConfig(config);
  }
}
