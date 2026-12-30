// The build of a document from its content and config. The work lives in
// build/ (#1276): drivers.ts runs the passes, pass.ts is one placement pass,
// balanced.ts the column-balancing passes; this module is their entry point.
export { BuildCancelledError } from './build/passTypes.js';
export type { BuildDocumentOptions, BuildPassInfo, BuildProgress, PassHints, CitingPageSlot, PassResult, CitingPageRefusal } from './build/passTypes.js';
export { buildDocumentPass } from './build/pass.js';
export { buildDocument, yieldToEventLoop, buildDocumentAsync, buildDocumentGen } from './build/drivers.js';
export { resolveJumpMarks } from './build/pageMarks.js';
export { createLayoutTapes, type LayoutTapes, type LayoutTapesOptions, type LayoutTapeStats } from './build/passReuse.js';

// The checkout's book and worker can release or query their checkpoints.
// Native requests keep their state inside the Rust session.
import { clearKeptMeasures } from './blocks/measureContentBlock/kept.js';
import { tapesRest } from './build/passTapes.js';
export const referenceCheckpoints = { clearKeptMeasures, tapesRest };
