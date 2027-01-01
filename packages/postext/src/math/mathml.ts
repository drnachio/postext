import { FormulaCache } from './cache.js';
import { mathProvider } from './engine.js';

/** One formula as MathML. */
export interface MathMLResult {
  /** A whole `<math>` element, in the MathML namespace. */
  mathml: string;
  /** Elements written that MathML Core lacks (`menclose` for `\boxed` …):
   *  a reader still shows their content. */
  unsupported: string[];
  /** Unrecognised macros (`\foo`), written as red text. */
  unknownMacros: string[];
  /** Equation labels (`\tag`), left out of the `<math>`:
   *  MathML Core has no labelled rows. */
  labels: string[];
  /** Diagnostic when the TeX does not parse. */
  error?: string;
}

/** Presentation MathML for `tex`, or null before the maths engine has
 *  started ({@link initMathEngine}). `display` writes `display="block"`. */
export function texToMathML(tex: string, display: boolean): MathMLResult | null {
  return mathProvider()?.markup(tex, display) ?? null;
}

const cache = new FormulaCache<MathMLResult>(2 * 1024 * 1024);

/** {@link texToMathML}, cached by formula. */
export function mathMLOf(tex: string, display: boolean): MathMLResult | null {
  const key = `${display ? 'D' : 'I'}|${tex}`;
  const hit = cache.get(key);
  if (hit) return hit;
  const r = texToMathML(tex, display);
  if (!r) return null;
  cache.put(key, r, r.mathml);
  return r;
}

/** Forget every cached MathML string. */
export function clearMathMLCache(): void {
  cache.clear();
}
