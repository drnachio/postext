import { readFileSync } from 'node:fs';
import { forgetMeasuredFaces, noteMeasuredFace } from 'postext/shaping';
import { afterAll, beforeAll } from 'vitest';

/** Give the font shaper the same seven-pixel cell as StubCtx at the tested size. */
export function sevenPixelCells(advance: 210 | 350): void {
  const family = 'EB Garamond';
  beforeAll(() => {
    const bytes = readFileSync(new URL(`../../../../postext/src/__tests__/fixtures/measurement/Unit${advance}.ttf`, import.meta.url));
    noteMeasuredFace(family, 400, 'normal', bytes);
  });
  afterAll(() => forgetMeasuredFaces([family]));
}
