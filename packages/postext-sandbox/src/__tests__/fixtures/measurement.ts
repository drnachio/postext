import { readFileSync } from 'node:fs';
import { afterAll } from 'vitest';
import { forgetMeasuredFaces, noteMeasuredFace } from 'postext/shaping';
import { packagedLayoutId } from 'postext/worker';

/** Match a test's fixed canvas advance at the text size used in that test.
 *  Some suites build their document during collection, before beforeAll. */
export function fixedCells(advance: 160 | 210 | 350, family = 'EB Garamond', weights: readonly number[] = [400]): void {
  if (!packagedLayoutId) return;
  const file = new URL(`../../../../postext/src/__tests__/fixtures/measurement/Unit${advance}.ttf`, import.meta.url);
  const bytes = readFileSync(file);
  for (const weight of weights) {
    if (!noteMeasuredFace(family, weight, 'normal', bytes)) throw new Error('Invalid test font');
  }
  afterAll(() => forgetMeasuredFaces([family]));
}
