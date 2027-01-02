// The public cache holds detached geometry. A fresh request uses the
// current session even when the previous WASM instance has been replaced.
import { loadLayoutEngine } from '../knuthPlass/wasm/engine.js';
import { readyLanguageSession } from '../session/language.js';
import { SessionError } from '../session/index.js';
import type { MathProvider } from './engine.js';
import type { MathRender } from './types.js';
import type { MathMLResult } from './mathml.js';
import { errorMarkup, errorRender } from './failure.js';
import { FormulaCache } from './cache.js';

export async function startMath(): Promise<MathProvider> {
  await loadLayoutEngine();
  const cache = new FormulaCache<{ width: number | undefined; drawing: MathRender }>(8 * 1024 * 1024);
  return {
    draw(tex, display, em, options) {
      const height = options.lineBoxPx;
      const lineBoxPx = !display && height && height > 0 && Number.isFinite(height) ? height : undefined;
      const width = options.containerWidthPx;
      const containerWidthPx = width && width > 0 && Number.isFinite(width) ? width : undefined;
      // An inline source can contain a numbered environment. Let Rust
      // apply the measure before fitting it into the line. Keep only the
      // most recent inline measure so ordinary fractions moving between
      // columns do not retain duplicate paths.
      const key = `${display ? 'D' : 'I'}|${em}|${lineBoxPx ?? 0}|${display ? containerWidthPx ?? 0 : 0}|${tex}`;
      const cached = cache.get(key);
      if (cached && cached.width === containerWidthPx) return cached.drawing;
      try {
        const drawing = readyLanguageSession().request<MathRender>('formula', {
          format: 'drawing', tex, display, em, lineBoxPx, containerWidthPx,
        });
        // The SVG includes the measured size, view box and all ink.
        if (cached && cached.drawing.svg === drawing.svg) {
          cached.width = containerWidthPx;
          return cached.drawing;
        }
        cache.put(key, { width: containerWidthPx, drawing }, drawing.svg);
        return drawing;
      } catch (error) {
        if (!(error instanceof SessionError)) throw error;
        return errorRender(tex, display, em, error.message);
      }
    },
    markup(tex, display) {
      try {
        return readyLanguageSession().request<MathMLResult>('formula', { format: 'mathml', tex, display });
      } catch (error) {
        if (!(error instanceof SessionError)) throw error;
        return errorMarkup(tex, display, error.message);
      }
    },
    clear: () => cache.clear(),
  };
}
