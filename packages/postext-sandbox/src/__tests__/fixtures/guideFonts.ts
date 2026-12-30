// @ts-expect-error -- Node runs the tests. The browser package has no Node types.
import { readFileSync } from 'node:fs';
import { afterAll } from 'vitest';
import { noteMeasuredFace, forgetMeasuredFaces } from 'postext/shaping';
import { packagedLayoutId } from 'postext/worker';

/** Give the packaged engine the advances the guide tests use on Canvas.
 *  Rebuild the test files with make_guide_fonts.py after editing them. */
export function guideFonts(lang: 'ja' | 'zh') {
  if (!packagedLayoutId) return;
  const families = new Set<string>();
  const load = (family: string, file: string, weight: number | string) => {
    const bytes = readFileSync(new URL(`./Guide-${file}.ttf`, import.meta.url));
    for (const style of ['normal', 'italic']) {
      if (!noteMeasuredFace(family, weight, style, bytes)) throw new Error('Invalid guide test face');
    }
    families.add(family);
  };
  const id = lang === 'ja' ? 'JP' : 'SC';
  load('Noto Serif ' + id, lang + '-serif', '100 600');
  load('Noto Serif ' + id, lang + '-serifBold', '700 900');
  load('Noto Sans ' + id, lang + '-sans', '100 900');
  load('Geist Mono', 'mono', '100 900');
  afterAll(() => forgetMeasuredFaces(families));
}
