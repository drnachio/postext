import { readFileSync } from 'node:fs';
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

/** Supply the exact advances and ink boxes of the artificial Canvas
 *  used by these tests. Only the PDF writer uses the real font file. */
export function layoutTestFace(family: string, name: 'TestCells' | 'TestWidths'): void {
  if (!packagedLayoutId) return;
  const file = new URL(`../../../postext/src/__tests__/fixtures/measurement/${name}.ttf`, import.meta.url);
  layoutFaces({ [family]: readFileSync(file) });
}
