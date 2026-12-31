// Static assets for the SCO launch page, including its links when scripts are off.
import type { ScoData } from './types.js';

/** The player's style sheet. */
export const PLAYER_CSS = `@charset "UTF-8";
html, body { margin: 0; height: 100%; }
body { display: flex; flex-direction: column; background: #e9e9ec; color: #1d1d1f; font: 400 16px/1.4 system-ui, -apple-system, "Segoe UI", sans-serif; }
.pt-sco-bar { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 12px; padding: 6px 12px; background: #fff; border-bottom: 1px solid #d2d2d7; }
.pt-sco-title { flex: 1 1 12em; margin: 0; font-size: 1rem; font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.pt-sco-toc { min-height: 44px; max-width: 100%; padding: 0 8px; font: inherit; border: 1px solid #86868b; border-radius: 8px; background: #fff; color: inherit; }
.pt-sco-turns { display: flex; align-items: center; gap: 8px; }
.pt-sco-turn { min-width: 44px; min-height: 44px; font: inherit; font-size: 1.2rem; border: 1px solid #86868b; border-radius: 8px; background: #fff; color: inherit; cursor: pointer; }
.pt-sco-turn:disabled { opacity: .4; cursor: default; }
.pt-sco-turn:focus-visible, .pt-sco-toc:focus-visible { outline: 3px solid #1a5fb4; outline-offset: 2px; }
.pt-sco-where { min-width: 5em; text-align: center; font-variant-numeric: tabular-nums; }
.pt-sco-stage { position: relative; flex: 1 1 auto; min-height: 0; overflow: auto; }
.pt-sco-sheet { position: relative; }
.pt-sco-frame { display: block; border: 0; background: #fff; }
.pt-sco-fixed .pt-sco-stage { display: flex; align-items: center; justify-content: center; overflow: hidden; }
.pt-sco-fixed .pt-sco-sheet { overflow: hidden; box-shadow: 0 2px 12px rgba(0,0,0,.18); }
.pt-sco-fixed .pt-sco-frame { position: absolute; left: 0; top: 0; transform-origin: 0 0; }
.pt-sco-flow .pt-sco-stage { overflow: hidden; }
.pt-sco-flow .pt-sco-sheet, .pt-sco-flow .pt-sco-frame { width: 100%; height: 100%; }
.pt-sco-links { padding: 16px 24px; }
@media (prefers-color-scheme: dark) {
  body { background: #1c1c1e; color: #f5f5f7; }
  .pt-sco-bar { background: #2c2c2e; border-color: #3a3a3c; }
  .pt-sco-toc, .pt-sco-turn { background: #3a3a3c; border-color: #636366; }
}
`;

const escapeHtml = (s: string): string => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

/** The JSON of a data block, safe inside a `<script>`. */
const scriptJson = (value: unknown): string =>
  JSON.stringify(value).replace(/</g, '\\u003c').replace(/>/g, '\\u003e').replace(/&/g, '\\u0026').replace(/\u2028/g, '\\u2028').replace(/\u2029/g, '\\u2029');

/** A SCO's launch page: the player over its documents. `base` is the way
 *  from the page to the package's root (`''` at the root). Without script,
 *  the page lists links to its documents. */
export function scoPage(data: ScoData, base = ''): string {
  return `<!DOCTYPE html>
<html lang="${escapeHtml(data.lang)}" dir="${data.dir}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${escapeHtml(data.title === data.book ? data.title : `${data.title} · ${data.book}`)}</title>
<link rel="stylesheet" href="${base}player/player.css">
<script type="application/json" id="pt-scorm">${scriptJson(data)}</script>
<script src="${base}player/player.js" defer></script>
</head>
<body>
<nav class="pt-sco-links"><h1>${escapeHtml(data.title)}</h1><ol>
${data.docs.map((d) => `<li><a href="${escapeHtml(d.href)}">${escapeHtml(d.label)}</a></li>`).join('\n')}
</ol></nav>
</body>
</html>
`;
}
