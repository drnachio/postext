// The foreground Rust session used by synchronous builds and keystrokes.
// Only the latest set of tapes owns a live session. Other builds must not
// pin their books or replace a chapter that the host is editing.
import type { PostextContent, PostextConfig } from '../types.js';
import { readyLayoutEngine } from '../knuthPlass/wasm/engine.js';
import { measuredFiles, measuredFaceRevision } from '../shaping/measuredFiles.js';
import { SessionLibrary } from '../session/index.js';
import { NativeLayout, nativeObstacle, type NativeBuild } from '../vdt/nativeLayout.js';
import type { VDTDocument } from '../vdt.js';
import type { LayoutTapes, LayoutTapesOptions, LayoutTapeStats } from './build/tapeTypes.js';

class History implements LayoutTapes {
  constructor(readonly threshold: number) {}
  resting = false;
  stats: LayoutTapeStats = { passes: 0, startedAt: [], reasons: [], placedAgain: 0, pagesKept: [], rejoinedAt: [], pagesTaken: [], apartAt: [], builtAgain: false };
}

/** Retain one native document between edits. */
export function createLayoutTapes(options?: LayoutTapesOptions): LayoutTapes {
  return new History(options?.restBelowPages ?? 0);
}

interface Held {
  instance: WebAssembly.Instance;
  generation: number;
  layout: NativeLayout;
  tapes: LayoutTapes;
  markdown: string;
  doc: VDTDocument;
}

let held: Held | undefined;

function layoutInstance(): WebAssembly.Instance {
  const instance = readyLayoutEngine();
  if (!instance) throw new Error('postext: await initLineBreaker() or use buildDocumentAsync() before synchronous layout in a browser');
  return instance;
}

/** A short-lived layout with the caller's registered faces. */
export function openLayout(instance: WebAssembly.Instance = layoutInstance()): NativeLayout {
  const layout = new NativeLayout(new SessionLibrary(instance.exports), { bundledFonts: true });
  try {
    for (const { family, weight: [lo, hi], style, bytes, unicodeRange } of measuredFiles()) {
      layout.registerFont(bytes, {
        family, weight: Math.min(hi, Math.max(lo, 400)), italic: style === 'italic',
        ...(unicodeRange ? { unicodeRange } : {}),
      }, lo === hi ? String(lo) : `${lo} ${hi}`);
    }
    return layout;
  } catch (error) {
    layout.close();
    throw error;
  }
}

/** A cheap flow check when the budget rules out a full build. */
export function localEdit(tapes: LayoutTapes, markdown: string, edit: { start: number; end: number; text: string }): boolean {
  if (!held || held.tapes !== tapes || held.markdown !== markdown
    || held.instance !== readyLayoutEngine() || held.generation !== measuredFaceRevision()) return false;
  return held.layout.session.preview({ chapter: 0, ...edit })?.preservesFlow === true;
}

export function compose(
  content: PostextContent, config?: PostextConfig, tapes?: LayoutTapes,
): { doc: VDTDocument; reflow: NativeBuild['reflow'] } {
  const reason = nativeObstacle(content, config);
  if (reason) throw new Error(`postext: native layout unavailable (${reason})`);
  const instance = layoutInstance();
  const history = tapes instanceof History ? tapes : undefined;
  const retain = tapes && !history?.resting;
  const generation = measuredFaceRevision();
  if (held && (held.instance !== instance || held.generation !== generation || (tapes && held.tapes !== tapes))) {
    if (held.instance === instance) held.layout.close();
    held = undefined;
  }
  const before = retain ? held?.doc : undefined;
  const layout = (retain && held?.layout) || openLayout(instance);
  if (retain) held = undefined;
  let kept = false;
  try {
    const book = layout.book(content, config);
    const doc = book?.doc ?? layout.document(content, config);
    const reflow = book ? undefined : layout.reflow;
    if (history) {
      // Report the exact paragraph Rust replaced when known. A region
      // can start before its first damaged box, so use a conservative
      // start there. Count only page objects the caller can reuse.
      const pages = before ? doc.pages.reduce((n, p, k) => n + Number(p === before.pages[k]), 0) : 0;
      const start = reflow === 'paragraph' ? layout.changedBlock ?? 0 : 0;
      history.stats = {
        passes: 1, startedAt: [start], reasons: reflow && !start ? [reflow] : [], placedAgain: 0,
        pagesKept: [pages], rejoinedAt: [], pagesTaken: [], apartAt: [], builtAgain: false,
      };
      history.resting = doc.pages.length < history.threshold;
    }
    if (retain && tapes && !history?.resting && !book) {
      held = { instance, generation, layout, tapes, markdown: content.markdown, doc };
      kept = true;
    }
    return { doc, reflow };
  } finally {
    if (!kept) layout.close();
  }
}
