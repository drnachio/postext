// Lightweight cover thumbnail for the built-in Postext guide in the preset
// picker: pure SVG shapes on the cover's night ground, rendered synchronously
// before the `.postext` bundle is fetched. System fonts only — an SVG shown
// as an image cannot load web fonts.

const C = {
  night: '#0e1014',
  grid: '#171b22',
  page: '#161920',
  pageEdge: '#2a2f39',
  word: '#363d4a',
  wordSoft: '#232833',
  blue: '#2b4acb',
  blueSoft: '#3d5bd6',
  gilt: '#d8a21a',
  giltSoft: '#8a6a1c',
  white: '#f4f1ea',
  vermilion: '#c0452f',
};

function prng(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

const r1 = (v: number): string => (Math.round(v * 10) / 10).toString();
const rect = (x: number, y: number, w: number, h: number, fill: string, rx = 0): string =>
  `<rect x="${r1(x)}" y="${r1(y)}" width="${r1(w)}" height="${r1(h)}"${rx ? ` rx="${rx}"` : ''} fill="${fill}"/>`;

function wordLine(rand: () => number, x: number, y: number, width: number, last: boolean, indent: number, fill: string): string {
  const space = 5;
  const words: number[] = [];
  const target = last ? width * (0.3 + rand() * 0.5) : width - indent;
  let used = 0;
  while (used < target) {
    const w = 7 + Math.floor(rand() * rand() * 38);
    if (used + w > target && words.length > 2) break;
    words.push(w);
    used += w + space;
  }
  const natural = words.reduce((s, w) => s + w, 0);
  const gap = last || words.length < 2 ? space : (target - natural) / (words.length - 1);
  let cx = x + indent;
  let out = '';
  for (const w of words) {
    out += rect(cx, y, w, 5, fill, 1.2);
    cx += w + gap;
  }
  return out;
}

function column(rand: () => number, x: number, top: number, bottom: number, width: number, pitch: number, fill: string): string {
  let out = '';
  let y = top;
  let left = 3 + Math.floor(rand() * 7);
  let first = true;
  while (y + 5 <= bottom) {
    out += wordLine(rand, x, y, width, left === 1, first ? 14 : 0, fill);
    y += pitch;
    left--;
    first = false;
    if (left === 0) {
      left = 3 + Math.floor(rand() * 8);
      first = true;
    }
  }
  return out;
}

function coverArtSvg(): string {
  const vw = 1080;
  const vh = 840;
  const rand = prng(1983);
  const pitch = 11;
  let grid = '';
  for (let y = 38; y < vh; y += pitch) grid += rect(0, y + 5, vw, 0.8, C.grid);

  const pw = 462;
  const ph = 616;
  const sx = (vw - 2 * pw) / 2;
  const sy = 92;
  const colW = (pw - 88 - 20) / 2;

  let pages = `<rect x="${sx}" y="${sy}" width="${2 * pw}" height="${ph}" fill="${C.page}" stroke="${C.pageEdge}" stroke-width="1.2"/>`;
  pages += `<path d="M${sx + pw},${sy} L${sx + pw},${sy + ph}" stroke="${C.pageEdge}" stroke-width="1.2"/>`;
  const vx = sx + 44;
  const bandH = 150;
  pages += rect(sx, sy, pw, bandH, C.blue);
  pages += rect(vx, sy + 34, 60, 4, C.white, 1) + rect(vx, sy + 52, 220, 16, C.white, 2) + rect(vx, sy + 74, 150, 16, C.white, 2);
  pages += rect(sx, sy + bandH, pw, 4, C.night);
  const vTop = sy + bandH + 24;
  pages += column(rand, vx, vTop, sy + ph - 48, colW, pitch, C.word);
  pages += column(rand, vx + colW + 20, vTop, sy + ph - 48, colW, pitch, C.word);

  const rx = sx + pw + 44;
  const rTop = sy + 53;
  const figH = 132;
  pages += rect(rx, rTop, colW, figH, C.wordSoft, 2);
  [0.35, 0.55, 0.42, 0.7, 0.95].forEach((v, i) => {
    const bh = (figH - 40) * v;
    pages += rect(rx + 16 + i * 27, rTop + figH - 22 - bh, 18, bh, i === 4 ? C.gilt : C.blueSoft, 1.5);
  });
  pages += column(rand, rx, rTop + figH + 26, sy + ph - 48, colW, pitch, C.word);
  const qx = rx + colW + 20;
  pages += column(rand, qx, rTop, rTop + 150, colW, pitch, C.word);
  pages += rect(qx, rTop + 162, colW, 3, C.vermilion) + rect(qx, rTop + 176, colW * 0.92, 9, C.vermilion, 2);
  pages += column(rand, qx, rTop + 218, sy + ph - 48, colW, pitch, C.word);

  return `<svg x="-3" y="-3" width="216" height="168" viewBox="0 0 ${vw} ${vh}"><rect width="${vw}" height="${vh}" fill="${C.night}"/>${grid}${pages}</svg>`;
}

let cached: string | null = null;

/** Cover preview SVG for the preset shelf. */
export function coverThumbnailSvg(): string {
  if (cached !== null) return cached;
  cached = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 210 280">
  <rect width="210" height="280" fill="${C.night}"/>
  ${coverArtSvg()}
  <text x="20" y="198" font-family="Georgia, 'Times New Roman', serif" font-size="40" font-weight="700" fill="${C.white}">Postext</text>
  <rect x="20" y="208" width="34" height="1.6" fill="${C.gilt}"/>
</svg>`;
  return cached;
}
