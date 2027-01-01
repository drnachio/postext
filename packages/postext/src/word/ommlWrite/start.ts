import type { MathJaxConverter } from '../../math/converter.js';

/** The checkout can run the original Word converter for comparisons. */
export async function startConverter(): Promise<MathJaxConverter> {
  const { createMathJaxConverter } = await import('../../math/mathjax.js');
  return createMathJaxConverter();
}
