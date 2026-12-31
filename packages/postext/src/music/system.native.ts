// The installed engine measures the labels in Rust with the same faces
// as the chapter. No canvas or second copy of the font library is needed.
import { loadLayoutEngine } from '../knuthPlass/wasm/engine.js';
import { paragraphSession } from '../pipeline/nativeDesk.js';
import { measuredFaceRevision } from '../shaping/measuredFiles.js';
import type { NativeSession } from '../session/index.js';
import type { ScoreRenderOptions } from './types.js';
import { readSystem, type Drawing } from './drawing.js';

export async function prepareDrawing(): Promise<void> {
  await loadLayoutEngine();
}

export const drawingRevision = measuredFaceRevision;

export function drawSystem(
  session: NativeSession | undefined,
  svg: string,
  options: ScoreRenderOptions,
  width: number,
): Drawing | null {
  return readSystem(session ?? paragraphSession(), svg, options, width, !session);
}
