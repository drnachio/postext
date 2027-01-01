// node rust/migration/formula-browser.mjs PATH_TO_UNPACKED_POSTEXT
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { onPage } from './session-browser.mjs';

// Run against the actual installed browser entry. A text-only equation
// leaves no path that could hide a dropped letter from the pixel check.
async function inspectFormulaPage() {
  const api = await import('/index.js');
  await Promise.all([api.initLineBreaker(), api.initMathEngine()]);
  const pt = value => ({ value, unit: 'pt' });
  const page = { width: pt(220), height: pt(200), dpi: 72,
    sizePreset: 'custom', margins: { top: pt(18), bottom: pt(16), left: pt(18), right: pt(16) } };
  function painted(ctx, hex) {
    const { width, height } = ctx.canvas;
    const rgba = ctx.getImageData(0, 0, width, height).data;
    // A small serif may have no fully covered pixel. Measure the coverage
    // of the requested foreground over white, including a transparent
    // SVG background. Reject a grey placeholder or a different foreground.
    const [r, g, b] = hex.slice(1).match(/../g).map(c => 255 - parseInt(c, 16));
    const length = r * r + g * g + b * b;
    let n = 0;
    for (let i = 0; i < rgba.length; i += 4) {
      const alpha = rgba[i + 3] / 255;
      const x = (255 - rgba[i]) * alpha;
      const y = (255 - rgba[i + 1]) * alpha;
      const z = (255 - rgba[i + 2]) * alpha;
      const coverage = (x * r + y * g + z * b) / length;
      if (coverage >= 0.2 && coverage <= 1.01 &&
          Math.max(Math.abs(x - coverage * r), Math.abs(y - coverage * g), Math.abs(z - coverage * b)) <= 3) n++;
    }
    return n;
  }
  async function svgPixels(svg, hex) {
    const image = new Image();
    const url = URL.createObjectURL(new Blob([svg], { type: 'image/svg+xml' }));
    try {
      image.src = url;
      await image.decode();
      const svgCanvas = document.createElement('canvas');
      svgCanvas.width = 4 * image.naturalWidth;
      svgCanvas.height = 4 * image.naturalHeight;
      const ctx = svgCanvas.getContext('2d');
      ctx.drawImage(image, 0, 0, svgCanvas.width, svgCanvas.height);
      return painted(ctx, hex);
    } finally { URL.revokeObjectURL(url); }
  }
  const results = [];
  for (const display of [false, true]) {
    const markdown = display ? '$$\n\\text{ó}\n$$' : 'Read $\\text{ó}$.';
    for (const direct of [false, true]) {
      const hex = direct ? '#007852' : '#8422aa';
      const doc = api.buildDocument({ markdown }, { page, math: { color: { model: 'hex', hex } } });
      const math = display ? doc.blocks.find(b => b.type === 'mathDisplay').mathRender
        : doc.blocks.flatMap(b => b.lines.flatMap(l => l.segments ?? [])).find(s => s.kind === 'math').mathRender;
      const item = { display, direct, paths: math.paths.length, letter: math.fallbackText?.[0]?.text,
        svgInk: math.svg.includes(`color="${hex}"`), svgText: math.svg.includes('ó</text>'),
        svgPixels: await svgPixels(math.svg, hex), pagePixels: [] };
      const save = globalThis.OffscreenCanvas;
      try {
        // A 2D context can be refused, in which case the page uses vectors.
        if (direct) globalThis.OffscreenCanvas = class { getContext() { return null; } };
        for (const scale of [3, 1, 1.5, 3]) {
          const canvas = document.createElement('canvas');
          const ctx = canvas.getContext('2d', { willReadFrequently: true });
          api.renderPageToCanvas(doc.pages[0], doc, canvas, { scale });
          item.pagePixels.push(painted(ctx, hex));
        }
      } finally { globalThis.OffscreenCanvas = save; }
      results.push(item);
    }
  }
  return results;
}

if (!process.argv[2]) throw Error('Expected the directory of an unpacked postext package');
const dist = resolve(process.argv[2], 'dist');
const requests = [];
const rows = await onPage(page => page.evaluate(inspectFormulaPage), {
  answer(path) {
    if (!/^\/(?:[A-Za-z0-9_-]+\/)*[A-Za-z0-9_.-]+\.(js|wasm)$/.test(path)) return null;
    const wasm = path.endsWith('.wasm');
    if (wasm) requests.push(path);
    return {
      contentType: wasm ? 'application/wasm' : 'text/javascript',
      body: readFileSync(resolve(dist, path.slice(1))),
    };
  },
});
console.log(JSON.stringify({ rows, requests }));
assert.deepEqual(requests, ['/knuthPlass/wasm/postext.wasm']);
assert.equal(rows.length, 4);
for (const row of rows) {
  assert.equal(row.paths, 0);
  assert.equal(row.letter, 'ó');
  assert.ok(row.svgInk && row.svgText && row.svgPixels > 0);
  assert.ok(row.pagePixels.every(n => n > 0));
  assert.equal(row.pagePixels[0], row.pagePixels.at(-1));
}
