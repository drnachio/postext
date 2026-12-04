import { describe, it, expect } from 'vitest';
import { buildDocument, renderPageToCanvas } from '../../index.js';

// #1763: a page painted at `scale` leaves the context at the identity
// transform, so marks painted next with `paintAnnotations(…, { scale })`
// are not scaled twice.

function recordingCanvas(): { canvas: HTMLCanvasElement; calls: [string, unknown[]][] } {
  const calls: [string, unknown[]][] = [];
  const ctx = new Proxy({} as Record<string | symbol, unknown>, {
    get(target, key) {
      if (key === 'measureText') return (s: string) => ({ width: s.length * 7, actualBoundingBoxAscent: 7, actualBoundingBoxDescent: 2 });
      if (key in target) return target[key];
      return (...args: unknown[]) => {
        calls.push([String(key), args]);
        return undefined;
      };
    },
    set(target, key, value) {
      target[key] = value;
      return true;
    },
  });
  const canvas = { width: 1, height: 1, getContext: () => ctx, style: {}, dataset: {} } as unknown as HTMLCanvasElement;
  return { canvas, calls };
}

// Scratch canvases the painters make for themselves.
(globalThis as unknown as { document?: unknown }).document ??= { createElement: () => recordingCanvas().canvas };

describe('renderPageToCanvas', () => {
  it('leaves the context at the identity transform after a scaled page', () => {
    const doc = buildDocument({ markdown: '# Title\n\nA paragraph of text.' });
    const { canvas, calls } = recordingCanvas();
    renderPageToCanvas(doc.pages[0]!, doc, canvas, { scale: 2 });
    expect(calls.some(([name]) => name === 'scale' || name === 'setTransform')).toBe(true);
    const last = calls.filter(([name]) => name === 'scale' || name === 'setTransform' || name === 'translate').at(-1);
    expect(last).toEqual(['setTransform', [1, 0, 0, 1, 0, 0]]);
  });
});
