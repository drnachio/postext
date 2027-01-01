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
  const cache = new FormulaCache<MathRender>(8 * 1024 * 1024);
  return {
    draw(tex, display, em, options) {
      const height = options.lineBoxPx;
      const lineBoxPx = !display && height && height > 0 && Number.isFinite(height) ? height : undefined;
      const width = options.containerWidthPx;
      const containerWidthPx = display && width && width > 0 && Number.isFinite(width) ? width : undefined;
      const key = `${display ? 'D' : 'I'}|${em}|${lineBoxPx ?? 0}|${containerWidthPx ?? 0}|${tex}`;
      const cached = cache.get(key);
      if (cached) return cached;
      try {
        const drawing = readyLanguageSession().request<MathRender>('formula', {
          format: 'drawing', tex, display, em, lineBoxPx, containerWidthPx,
        });
        cache.put(key, drawing, drawing.svg);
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
