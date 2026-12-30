import { readFileSync } from 'node:fs';
import { afterAll, onTestFinished } from 'vitest';
import { noteMeasuredFace, forgetMeasuredFaces } from 'postext/shaping';
import { packagedLayoutId } from 'postext/worker';

/** In the installed engine the same font files go to composition and to the PDF writer. */
export function layoutFaces(
  faces: Record<string, Uint8Array | Uint8Array[]>,
  { range, weight = 400, variationSettings }: { range?: string | string[]; weight?: number; variationSettings?: string } = {},
): void {
  if (!packagedLayoutId) return;
  // Some suites compose when collecting tests, before the first beforeAll.
  for (const [family, input] of Object.entries(faces)) {
    const parts = Array.isArray(input) ? input : [input];
    parts.forEach((bytes, i) => {
      const unicodeRange = Array.isArray(range) ? range[i] : i ? range : undefined;
      const options = { ...(unicodeRange ? { unicodeRange } : {}), ...(variationSettings ? { variationSettings } : {}) };
      if (!noteMeasuredFace(family, weight, 'normal', bytes, options)) {
        throw new Error(`Cannot register ${family} slice ${i}`);
      }
    });
  }
  afterAll(() => forgetMeasuredFaces(Object.keys(faces)));
}

/** Supply the exact advances and ink boxes of the artificial Canvas
 *  used by these tests. Only the PDF writer uses the real font file. */
export function layoutTestFace(family: string, name: 'TestCells' | 'TestWidths'): void {
  if (!packagedLayoutId) return;
  const file = new URL(`../../../postext/src/__tests__/fixtures/measurement/${name}.ttf`, import.meta.url);
  layoutFaces({ [family]: readFileSync(file) });
}

/** Match the seven-pixel Canvas used by this test, at its own pixel size. */
export function sevenPixelFace(family: string, size: 12 | 16 | 18, weight = 400): void {
  if (!packagedLayoutId) return;
  const file = new URL(`../../../postext/src/__tests__/fixtures/measurement/SevenAt${size}.ttf`, import.meta.url);
  if (!noteMeasuredFace(family, weight, 'normal', readFileSync(file))) throw new Error(`Cannot register ${family}${size}`);
  onTestFinished(() => forgetMeasuredFaces([family]));
}
