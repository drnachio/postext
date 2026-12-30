// Public 2.x adapter. The distribution build installs this module in place
// of the reference build entry. It never imports its placement passes.
import type { PostextContent, PostextConfig } from '../types.js';
import type { MeasurementCache } from '../measure/index.js';
import { loadLayoutEngine, readyLayoutEngine } from '../knuthPlass/wasm/engine.js';
import { measuredFiles, measuredFaceRevision } from '../shaping/measuredFiles.js';
import { SessionLibrary } from '../session/index.js';
import { NativeLayout, nativeObstacle } from '../vdt/nativeLayout.js';
import type { VDTDocument } from '../vdt.js';
import { type BuildDocumentOptions, BuildCancelledError } from './build/passTypes.js';
import type { LayoutTapes } from './build/passTapes.js';
import { yieldToEventLoop } from './build/schedule.js';
import { contentHasScore, initMusicEngine, isMusicReady } from '../music/index.js';

export { BuildCancelledError, yieldToEventLoop };
export type { BuildDocumentOptions, BuildPassInfo, BuildProgress, PassHints, CitingPageSlot, PassResult, CitingPageRefusal } from './build/passTypes.js';
export { resolveJumpMarks } from './build/pageMarks.js';
export { createLayoutTapes, type LayoutTapes, type LayoutTapesOptions, type LayoutTapeStats } from './build/passTapes.js';

// Retain only the most recent interactive document. A build without tapes
// must not pin its book, or replace a chapter that the host is editing.
interface Held {
  instance: WebAssembly.Instance;
  generation: number;
  layout: NativeLayout;
  tapes: LayoutTapes;
}

let held: Held | undefined;

function open(instance: WebAssembly.Instance): NativeLayout {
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

function cancel(options?: BuildDocumentOptions): void {
  if (options?.shouldCancel?.()) throw new BuildCancelledError();
}

export function buildDocument(
  content: PostextContent, config?: PostextConfig, _cache?: MeasurementCache, options?: BuildDocumentOptions,
): VDTDocument {
  cancel(options);
  const reason = nativeObstacle(content, config);
  if (reason) throw new Error(`postext: native layout unavailable (${reason})`);
  const instance = readyLayoutEngine();
  if (!instance) throw new Error('postext: await initLineBreaker() or use buildDocumentAsync() before synchronous layout in a browser');
  const start = performance.now();
  const tapes = options?.tapes;
  const generation = measuredFaceRevision();
  if (held && (held.instance !== instance || held.generation !== generation || (tapes && held.tapes !== tapes))) {
    if (held.instance === instance) held.layout.close();
    held = undefined;
  }
  const layout = (tapes && held?.layout) || open(instance);
  if (tapes) held = { instance, generation, layout, tapes };
  let doc: VDTDocument;
  try {
    doc = layout.book(content, config)?.doc ?? layout.document(content, config);
  } catch (error) {
    if (tapes) {
      held = undefined;
      layout.close();
    }
    throw error;
  } finally {
    if (!tapes) layout.close();
  }
  const pages = doc.pages.length;
  const blocks = doc.blocks.length;
  options?.onPass?.({ pass: 1, tocRound: 0, ms: performance.now() - start, pages });
  options?.onProgress?.({ pass: 1, blocks, totalBlocks: blocks, pages });
  cancel(options);
  return options?.warnings === false ? { ...doc, contentWarnings: [] } : doc;
}

export function* buildDocumentGen(
  content: PostextContent, config?: PostextConfig, cache?: MeasurementCache, options?: BuildDocumentOptions,
): Generator<void, VDTDocument, void> {
  const doc = buildDocument(content, config, cache, options);
  yield;
  cancel(options);
  return doc;
}

export async function buildDocumentAsync(
  content: PostextContent, config?: PostextConfig, cache?: MeasurementCache,
  options?: BuildDocumentOptions & { yieldBetweenPasses?: () => Promise<void> },
): Promise<VDTDocument> {
  cancel(options);
  await loadLayoutEngine();
  if (contentHasScore(content) && !isMusicReady()) await initMusicEngine();
  cancel(options);
  const doc = buildDocument(content, config, cache, options);
  await (options?.yieldBetweenPasses ?? yieldToEventLoop)();
  cancel(options);
  return doc;
}
