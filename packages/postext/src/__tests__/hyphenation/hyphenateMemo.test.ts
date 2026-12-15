import { describe, it, expect } from 'vitest';
import { LiangHyphenator } from '../../hyphenation/liang.js';
import { PATTERNS } from '../../hyphenation/patterns/index.js';
import { hyphenateText } from '../../hyphenation/hyphenate.js';

describe('hyphenateText', () => {
  it('matches the dictionary applied to the whole text', () => {
    const reference = new LiangHyphenator(PATTERNS.es);
    const texts = [
      'La composición tipográfica editorial exige columnas alineadas y márgenes consistentes.',
      'Reevaluación   periódica\tdel plan; intervención (geriátrica) — enseñanza-aprendizaje.',
      'Visita https://ejemplo.org/ruta/larga y a/b y termina/',
      '  espacios al principio y al final  ',
    ];
    for (const text of texts) {
      expect(hyphenateText(text, 'es')).toBe(reference.hyphenateText(text));
      // Second call: from the memo.
      expect(hyphenateText(text, 'es')).toBe(reference.hyphenateText(text));
    }
  });
});
