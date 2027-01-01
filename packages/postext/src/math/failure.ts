import type { MathRender } from './types.js';
import type { MathMLResult } from './mathml.js';
import { escapeAttr } from '../util/xmlEscape.js';

export function errorRender(tex: string, displayMode: boolean, fontSizePx: number, message: string): MathRender {
  // Tiny red box so the error is still spatially present on the page.
  const widthPx = Math.max(8, fontSizePx * 0.8);
  const heightPx = fontSizePx;
  return {
    tex,
    displayMode,
    svg: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10" width="${widthPx}" height="${heightPx}"><rect x="0" y="0" width="10" height="10" fill="#c62828" opacity="0.15"/><rect x="0" y="0" width="10" height="10" fill="none" stroke="#c62828" stroke-width="0.5"/></svg>`,
    paths: [
      { d: 'M0 0L10 0L10 10L0 10Z', fill: '#c6282826' },
    ],
    viewBox: { minX: 0, minY: 0, width: 10, height: 10 },
    widthPx,
    heightPx,
    ascentPx: heightPx * 0.75,
    depthPx: heightPx * 0.25,
    scale: 1,
    error: message,
  };
}

export function errorMarkup(tex: string, display: boolean, error: string): MathMLResult {
  const source = escapeAttr(tex);
  const mathml = `<math xmlns="http://www.w3.org/1998/Math/MathML"${display ? ' display="block"' : ''} alttext="${source}"><merror><mtext>${source}</mtext></merror></math>`;
  return { mathml, unsupported: [], unknownMacros: [], labels: [], error };
}
