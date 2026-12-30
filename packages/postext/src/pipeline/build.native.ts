// Public 2.x adapter. The distribution build installs this module in place
// of the reference build entry. It never imports its placement passes.
import type { PostextContent, PostextConfig } from '../types.js';
import type { MeasurementCache } from '../measure/index.js';
import { loadLayoutEngine } from '../knuthPlass/wasm/engine.js';
import { setMeasureDpi } from '../shaping/fontFileMeasure.js';
import { configureHyphenation } from '../hyphenation/configure.js';
import { setHyphenationRules } from '../hyphenation/hyphenate.js';
import { compose } from './nativeDesk.js';
import { checkHostFaces } from './hostFonts.js';
import { defaultFontSet } from '../fonts/faces.js';
import { syncFontSet } from '../fonts/fontSet.js';
import { presentTag } from '../hyphenation/locale.js';
import type { VDTDocument } from '../vdt.js';
import { type BuildDocumentOptions, BuildCancelledError } from './build/passTypes.js';
import { yieldToEventLoop } from './build/schedule.js';
import { contentHasScore, initMusicEngine, isMusicReady } from '../music/index.js';

export { BuildCancelledError, yieldToEventLoop };
export type { BuildDocumentOptions, BuildPassInfo, BuildProgress, PassHints, CitingPageSlot, PassResult, CitingPageRefusal } from './build/passTypes.js';
export { resolveJumpMarks } from './build/pageMarks.js';
export { createLayoutTapes } from './nativeDesk.js';
export const referenceCheckpoints: {
  clearKeptMeasures(cache: MeasurementCache): void;
  tapesRest(tapes: import('./build/tapeTypes.js').LayoutTapes): boolean;
} | undefined = undefined;
export type { LayoutTapes, LayoutTapesOptions, LayoutTapeStats } from './build/tapeTypes.js';

function cancel(options?: BuildDocumentOptions): void {
  if (options?.shouldCancel?.()) throw new BuildCancelledError();
}

export function buildDocument(
  content: PostextContent, config?: PostextConfig, cache?: MeasurementCache, options?: BuildDocumentOptions,
): VDTDocument {
  cancel(options);
  const start = performance.now();
  const fontSet = options?.fontSet === undefined ? defaultFontSet() : options.fontSet;
  if (fontSet) syncFontSet(fontSet);
  const { doc: laid, names } = compose(content, config, options?.tapes, cache);
  const doc = options?.warnings === false ? laid : checkHostFaces(laid, config, fontSet);
  setMeasureDpi(doc.config.page.dpi);
  const rules = configureHyphenation(doc.config);
  if (names?.length) setHyphenationRules({ ...rules, names });
  const pages = doc.pages.length;
  const blocks = doc.blocks.length;
  options?.onPass?.({ pass: 1, tocRound: 0, ms: performance.now() - start, pages });
  options?.onProgress?.({ pass: 1, blocks, totalBlocks: blocks, pages });
  cancel(options);
  // Publication metadata belongs to the caller. A retained session
  // can serve another edition with the same layout settings.
  const editionLocale = presentTag(options?.editionLocale);
  if (!editionLocale && options?.warnings !== false) return doc;
  return {
    ...doc,
    ...(editionLocale ? { editionLocale } : {}),
    ...(options?.warnings === false ? { contentWarnings: [] } : {}),
  };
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
