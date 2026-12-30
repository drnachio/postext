// @ts-expect-error -- Node runs the tests. The browser package has no Node types.
import { readFileSync } from 'node:fs';
import { afterAll } from 'vitest';
import { forgetMeasuredFaces, noteMeasuredFace } from 'postext/shaping';
import { packagedLayoutId } from 'postext/worker';

/** Match a test's fixed canvas advance at the text size used in that test.
 *  Some suites build their document during collection, before beforeAll. */
export function fixedCells(advance: 160 | 168 | 210 | 350 | 420 | 875 | 'mixed', family = 'EB Garamond', weights: readonly number[] = [400]): void {
  if (!packagedLayoutId) return;
  // The mixed Han–Latin stub at 16px measures a 16px cell, 8px letters and 4px spaces.
  const name = advance === 'mixed' ? 'TestCells' : `Unit${advance}`;
  const file = new URL(`../../../../postext/src/__tests__/fixtures/measurement/${name}.ttf`, import.meta.url);
  const bytes = readFileSync(file);
  for (const weight of weights) {
    if (!noteMeasuredFace(family, weight, 'normal', bytes)) throw new Error('Invalid test font');
  }
  afterAll(() => forgetMeasuredFaces([family]));
}
