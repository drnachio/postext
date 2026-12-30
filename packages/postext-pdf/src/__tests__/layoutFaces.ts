import { afterAll, beforeAll } from 'vitest';
import { noteMeasuredFace, forgetMeasuredFaces } from 'postext/shaping';
import { packagedLayoutId } from 'postext/worker';

/** In the installed engine the same font files go to composition and to the PDF writer. */
export function layoutFaces(faces: Record<string, Uint8Array | Uint8Array[]>, range?: string): void {
  if (!packagedLayoutId) return;
  beforeAll(() => {
    for (const [family, input] of Object.entries(faces)) {
      const parts = Array.isArray(input) ? input : [input];
      parts.forEach((bytes, i) => {
        if (!noteMeasuredFace(family, 400, 'normal', bytes, i && range ? { unicodeRange: range } : {})) {
          throw new Error(`Cannot register ${family} slice ${i}`);
        }
      });
    }
  });
  afterAll(() => forgetMeasuredFaces(Object.keys(faces)));
}
