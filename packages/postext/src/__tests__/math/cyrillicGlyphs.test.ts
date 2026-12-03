import { beforeAll, describe, expect, it } from 'vitest';
import { initMathEngine, renderMath } from '../../math/index.js';

// #1747: a formula's Cyrillic letters are glyph paths, as its Latin ones are,
// so that the canvas and the PDF paint them.
describe('Cyrillic letters in a formula', () => {
  beforeAll(() => initMathEngine());

  it('are paths, one per letter, in every alphabet and weight', () => {
    expect(renderMath('F_{\\text{тр}}', false, 20).paths).toHaveLength(3);
    for (const command of ['text', 'textbf', 'textit', 'mathrm']) {
      const letters = 'АяЁёЇїЄєҐґЎўЂђЈјЉљЊњЋћЏџЃѓЅѕЌќӘәҒғҚқҢңҰұҮүҺһӨөҖҗҘҙҠҡҪҫҲҳҶҷӢӣӮӯ';
      const r = renderMath(`\\${command}{${letters}}`, false, 20);
      expect(r.error).toBeUndefined();
      expect(r.svg).not.toContain('<text');
    }
  });

  it('stand italic where they are bare', () => {
    const bare = renderMath('S_{б}', false, 20);
    const upright = renderMath('S_{\\text{б}}', false, 20);
    expect(bare.paths).toHaveLength(2);
    expect(bare.paths[1]!.d).not.toBe(upright.paths[1]!.d);
  });
});
