import { describe, expect, it } from 'vitest';
import { svgEmbeddedPictures, transformScale } from './svgPictures.js';

/** The base64 of a PNG's first bytes: signature and an IHDR of this size. */
function pngHeader(width: number, height: number): string {
  const b = new Uint8Array(33);
  b.set([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13, 0x49, 0x48, 0x44, 0x52]);
  const v = new DataView(b.buffer);
  v.setUint32(16, width);
  v.setUint32(20, height);
  b.set([8, 6, 0, 0, 0], 24);
  return btoa(String.fromCharCode(...b));
}

describe('svgEmbeddedPictures (#1931)', () => {
  it('reads each embedded photo\'s pixels and the share of the figure it is drawn across', () => {
    const svg = `<?xml version="1.0"?>
<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 240 180" width="240pt">
  <defs><clipPath id="c"><rect width="120" height="90"/></clipPath></defs>
  <g transform="translate(10 10) scale(0.5)">
    <image width="4000" height="3000" transform="matrix(0.06 0 0 0.06 0 0)" xlink:href="data:image/png;base64,${pngHeader(4000, 3000)}"/>
  </g>
  <image x="120" width="120" height="90" href="data:image/png;base64,${pngHeader(800, 600)}" />
  <image width="50" height="50" href="figures/linked.png"/>
</svg>`;
    const found = svgEmbeddedPictures(svg);
    expect(found.map((p) => [p.pxWidth, p.pxHeight])).toEqual([[4000, 3000], [800, 600]]);
    // 4000 × 0.06 × 0.5 = 120 of 240.
    expect(found[0]!.share).toBeCloseTo(0.5, 6);
    expect(found[1]!.share).toBeCloseTo(0.5, 6);
  });

  it('reads the scale of a transform list', () => {
    expect(transformScale('translate(5,5) rotate(30)')).toBe(1);
    expect(transformScale('scale(0.25, 0.5)')).toBe(0.25);
    expect(transformScale('matrix(0 0.5 -0.5 0 10 10)')).toBeCloseTo(0.5, 6);
    expect(transformScale(undefined)).toBe(1);
  });
});
