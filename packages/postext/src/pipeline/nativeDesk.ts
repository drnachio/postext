// The foreground Rust session used by synchronous builds and keystrokes.
// Keep at most one live session. An explicit editor tape has priority
// over reuse through a MeasurementCache. Never keep a second copy of a
// chapter's measured blocks in the JS cache.
import type { PostextContent, PostextConfig } from '../types.js';
import type { MeasurementCache } from '../measure/types.js';
import { measurementGeneration } from '../measure/canvas/state.js';
import { documentOfTree } from '../vdt/nativeTree.js';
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
  checkpoint?: { tapes: LayoutTapes; markdown: string; doc: VDTDocument };
  measurements?: Owner;
}

// Cache identity without a strong reference to the caller's cache or
// the independent standalone measurements it may hold.
interface Owner { generation: number }
const owners = new WeakMap<MeasurementCache, Owner>();

function ownerOf(cache: MeasurementCache): Owner {
  const generation = measurementGeneration();
  let owner = owners.get(cache);
  if (!owner || owner.generation !== generation) {
    owner = { generation };
    owners.set(cache, owner);
  }
  return owner;
}

// Only tapes promise structural sharing between results. A build with
// a measurement cache can reuse Rust layout but returns fresh pages, so
// mutations by the caller never affect later builds.
function fromMeasurements(layout: NativeLayout, content: PostextContent, config?: PostextConfig): VDTDocument {
  const { tree, config: resolved, faces } = layout.build(content, config);
  return documentOfTree(tree, resolved, faces);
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
    for (const { family, weight: [lo, hi], style, bytes, unicodeRange, variations } of measuredFiles()) {
      layout.registerFont(bytes, {
        family, weight: Math.min(hi, Math.max(lo, 400)), italic: style === 'italic',
        ...(unicodeRange ? { unicodeRange } : {}),
        ...(variations.length ? { axes: Object.fromEntries(variations) } : {}),
      }, lo === hi ? String(lo) : `${lo} ${hi}`);
    }
    return layout;
  } catch (error) {
    layout.close();
    throw error;
  }
}

/** Paragraph queries share the registered faces of the current desk.
 *  They use separate scratch space and leave its publication untouched. */
export function paragraphSession() {
  const instance = layoutInstance();
  const generation = measuredFaceRevision();
  if (!held || held.instance !== instance || held.generation !== generation) {
    if (held?.instance === instance) held.layout.close();
    held = { instance, generation, layout: openLayout(instance) };
  }
  return held.layout.session;
}

/** A cheap flow check when the budget rules out a full build. */
export function localEdit(tapes: LayoutTapes, markdown: string, edit: { start: number; end: number; text: string }): boolean {
  if (!held || held.checkpoint?.tapes !== tapes || held.checkpoint.markdown !== markdown
    || held.instance !== readyLayoutEngine() || held.generation !== measuredFaceRevision()) return false;
  return held.layout.session.preview({ chapter: 0, ...edit })?.preservesFlow === true;
}

export function compose(
  content: PostextContent, config?: PostextConfig, tapes?: LayoutTapes, cache?: MeasurementCache,
): { doc: VDTDocument; names?: string[]; reflow: NativeBuild['reflow'] } {
  const reason = nativeObstacle(content, config);
  if (reason) throw new Error(`postext: native layout unavailable (${reason})`);
  const instance = layoutInstance();
  const history = tapes instanceof History ? tapes : undefined;
  const measurements = !tapes && cache && !held?.checkpoint ? ownerOf(cache) : undefined;
  const retain = measurements || (tapes && !history?.resting);
  const generation = measuredFaceRevision();
  if (held && (held.instance !== instance || held.generation !== generation
    || (tapes && held.checkpoint?.tapes !== tapes)
    || (measurements && held.measurements !== measurements))) {
    if (held.instance === instance) held.layout.close();
    held = undefined;
  }
  const before = retain ? held?.checkpoint?.doc : undefined;
  const layout = (retain && held?.layout) || openLayout(instance);
  if (retain) held = undefined;
  let kept = false;
  try {
    const book = layout.book(content, config);
    const doc = book?.doc ?? (measurements ? fromMeasurements(layout, content, config) : layout.document(content, config));
    const reflow = book ? undefined : layout.reflow;
    const names = doc.config.citations.hyphenateNames ? undefined : layout.session.citedNames();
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
    if (retain && !history?.resting && !book) {
      const checkpoint = tapes && { tapes, markdown: content.markdown, doc };
      held = { instance, generation, layout, checkpoint, measurements };
      kept = true;
    }
    return { doc, names, reflow };
  } finally {
    if (!kept) layout.close();
  }
}
