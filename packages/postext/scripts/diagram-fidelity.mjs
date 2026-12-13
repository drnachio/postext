#!/usr/bin/env node
// The diagram layout fidelity suite (#1970), outside the main test run:
// lays out every case of src/diagrams/fidelity/suite.ts in the book theme
// and the Mermaid look, measured with real font advances, prints the
// scores, writes them (and one sheet of drawings per case) to the output
// folder, and with --record keeps the scores in diagram-fidelity.scores.json.
// When mermaid-cli runs here (`mmdc` on the PATH, or MMDC=/path/to/mmdc),
// Mermaid's own drawing stands beside Postext's and its crossings are not
// measured (it gives no geometry) but its picture is there to compare.
//
//   pnpm --filter postext exec tsc -p .   # the suite runs from dist
//   node packages/postext/scripts/diagram-fidelity.mjs [outDir] [--record]
import { createRequire } from 'node:module';
import { execFileSync } from 'node:child_process';
import { mkdirSync, writeFileSync, readFileSync, existsSync } from 'node:fs';
import { join, dirname } from 'node:path';
import { tmpdir } from 'node:os';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const pkg = join(here, '..');
const args = process.argv.slice(2);
const record = args.includes('--record');
const outDir = args.find((a) => !a.startsWith('--')) ?? join(tmpdir(), 'postext-diagram-fidelity');
mkdirSync(outDir, { recursive: true });

// Fonts and pictures come from the command line package's own tools.
const cliRequire = createRequire(join(pkg, '..', 'postext-cli', 'package.json'));
const { createCanvas, loadImage } = cliRequire('@napi-rs/canvas');
const { Resvg } = cliRequire('@resvg/resvg-js');

const { FIDELITY_CASES, measureCase } = await import(join(pkg, 'dist', 'diagrams', 'fidelity', 'suite.js'));

const probe = createCanvas(4, 4).getContext('2d');
const measure = (text, face) => {
  probe.font = `${face.italic ? 'italic ' : ''}${face.weight} ${face.size}px "${face.family}"`;
  return probe.measureText(text).width;
};

const toPng = (svg, zoom = 2) => new Resvg(svg, { background: 'white', fitTo: { mode: 'zoom', value: zoom }, font: { loadSystemFonts: true, defaultFontFamily: 'Helvetica' } }).render().asPng();

const mmdc = process.env.MMDC || (() => { try { return execFileSync('which', ['mmdc'], { encoding: 'utf8' }).trim(); } catch { return ''; } })();
const mermaidPng = (c) => {
  if (!mmdc) return null;
  const src = join(outDir, `${c.name}.mmd`);
  const png = join(outDir, `${c.name}.mermaid.png`);
  writeFileSync(src, c.source);
  try {
    execFileSync(mmdc, ['-i', src, '-o', png, '-b', 'white', '-s', '2'], { stdio: 'ignore', timeout: 60000 });
    return existsSync(png) ? readFileSync(png) : null;
  } catch { return null; }
};

const THEMES = ['book', 'mermaid-default'];
const KEYS = ['crossings', 'nodeOverlaps', 'labelOverlaps', 'labelEdgeHits', 'edgeNodeHits', 'excessBends', 'decisionJogs'];
const scores = {};
const lines = [];
for (const c of FIDELITY_CASES) {
  const tiles = [];
  for (const theme of THEMES) {
    const r = measureCase(c, theme, measure);
    const m = r.metrics;
    scores[`${c.name}/${theme}`] = { ...Object.fromEntries(KEYS.map((k) => [k, m[k]])), stretch: +m.stretch.toFixed(3), aspect: +m.aspect.toFixed(3), order: +r.orderScore.toFixed(3), ...(r.orderBroken.length ? { orderBroken: r.orderBroken } : {}) };
    lines.push(`${(c.name + '/' + theme).padEnd(34)} ${KEYS.map((k) => `${k}=${m[k]}`).join(' ')} stretch=${m.stretch.toFixed(2)} aspect=${m.aspect.toFixed(2)} order=${r.orderScore.toFixed(2)}`);
    const png = toPng(r.system.svg);
    writeFileSync(join(outDir, `${c.name}.${theme}.png`), png);
    tiles.push({ label: `Postext · ${theme}`, png });
  }
  const mp = mermaidPng(c);
  if (mp) tiles.push({ label: 'Mermaid (mermaid-cli)', png: mp });
  // One sheet per case: the drawings side by side, a caption over each.
  const imgs = await Promise.all(tiles.map((t) => loadImage(t.png)));
  const pad = 24;
  const head = 40;
  const W = imgs.reduce((s, im) => s + im.width + pad, pad);
  const H = Math.max(...imgs.map((im) => im.height)) + head + pad;
  const sheet = createCanvas(W, H);
  const g = sheet.getContext('2d');
  g.fillStyle = '#ffffff';
  g.fillRect(0, 0, W, H);
  g.fillStyle = '#333333';
  g.font = '22px Helvetica';
  let x = pad;
  imgs.forEach((im, i) => {
    g.fillText(`${c.name} — ${tiles[i].label}`, x, 28);
    g.drawImage(im, x, head);
    g.strokeStyle = '#dddddd';
    g.strokeRect(x - 0.5, head - 0.5, im.width + 1, im.height + 1);
    x += im.width + pad;
  });
  writeFileSync(join(outDir, `${c.name}.sheet.png`), await sheet.encode('png'));
}
console.log(lines.join('\n'));
console.log(mmdc ? `Mermaid drawings from ${mmdc}` : 'mermaid-cli not found: Postext drawings only (set MMDC or put mmdc on the PATH)');
writeFileSync(join(outDir, 'scores.json'), `${JSON.stringify(scores, null, 2)}\n`);
if (record) writeFileSync(join(here, 'diagram-fidelity.scores.json'), `${JSON.stringify(scores, null, 2)}\n`);
console.log(`Sheets and scores in ${outDir}`);
