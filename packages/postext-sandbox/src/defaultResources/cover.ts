// Cover artwork of the built-in Postext guide: an open spread laid out the
// way the engine sees it — justified lines of word boxes on a baseline grid,
// a chapter band, a floated figure — on the cover's night ground, with one
// line opened up into Knuth-Plass boxes, glue and a flagged penalty, and
// crop marks at the trim. Pure shapes (no text), so it reads the same in
// every backend and stays vector in the PDF. Deterministic: a seeded
// generator draws the word widths.

import { byLang, type GuideLang } from './lang.js';

/** Canvas size in SVG units: 216 × 168 mm (the cover band, 3 mm of bleed
 *  each side) at 5 units per millimetre. */
export const COVER_VW = 1080;
export const COVER_VH = 840;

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

/** Mulberry32: a small seeded PRNG. */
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

function rect(x: number, y: number, w: number, h: number, fill: string, rx = 0): string {
  return `<rect x="${r1(x)}" y="${r1(y)}" width="${r1(w)}" height="${r1(h)}"${rx ? ` rx="${rx}"` : ''} fill="${fill}"/>`;
}

interface LineOpts {
  x: number;
  y: number;
  width: number;
  last: boolean;
  indent: number;
  fill: string;
}

/** One justified line of word boxes; the last line of a paragraph ends
 *  short. Returns the boxes' SVG. */
function wordLine(rand: () => number, o: LineOpts, h: number): string {
  const space = 5;
  const words: number[] = [];
  const target = o.last ? o.width * (0.3 + rand() * 0.5) : o.width - o.indent;
  let used = 0;
  while (used < target) {
    const w = 7 + Math.floor(rand() * rand() * 38);
    if (used + w > target && words.length > 2) break;
    words.push(w);
    used += w + space;
  }
  const natural = words.reduce((s, w) => s + w, 0);
  const gap = o.last || words.length < 2 ? space : (target - natural) / (words.length - 1);
  let x = o.x + o.indent;
  let out = '';
  for (const w of words) {
    out += rect(x, o.y, w, h, o.fill, 1.2);
    x += w + gap;
  }
  return out;
}

interface ColumnOpts {
  x: number;
  top: number;
  bottom: number;
  width: number;
  pitch: number;
}

/** A column of paragraphs set line by line on the grid. */
function column(rand: () => number, o: ColumnOpts, fill: string): string {
  let out = '';
  let y = o.top;
  let left = 3 + Math.floor(rand() * 7);
  let first = true;
  while (y + 5 <= o.bottom) {
    const last = left === 1;
    out += wordLine(rand, { x: o.x, y, width: o.width, last, indent: first ? 14 : 0, fill }, 5);
    y += o.pitch;
    left--;
    first = false;
    if (left === 0) {
      left = 3 + Math.floor(rand() * 8);
      first = true;
    }
  }
  return out;
}

/** Crop marks at the four corners of a trim box. */
function cropMarks(x: number, y: number, w: number, h: number): string {
  const len = 22;
  const off = 8;
  const l = (x1: number, y1: number, x2: number, y2: number) =>
    `<path d="M${r1(x1)},${r1(y1)} L${r1(x2)},${r1(y2)}" stroke="${C.gilt}" stroke-width="1.4" fill="none"/>`;
  return [
    l(x - off - len, y, x - off, y), l(x, y - off - len, x, y - off),
    l(x + w + off, y, x + w + off + len, y), l(x + w, y - off - len, x + w, y - off),
    l(x - off - len, y + h, x - off, y + h), l(x, y + h + off, x, y + h + off + len),
    l(x + w + off, y + h, x + w + off + len, y + h), l(x + w, y + h + off, x + w, y + h + off + len),
  ].join('');
}

/** The highlighted line: gilt boxes, glue springs between them and a
 *  flagged penalty at the break — the Knuth-Plass model drawn at scale. */
function modelLine(x: number, y: number, width: number): string {
  const h = 22;
  const widths = [58, 34, 76, 28, 52, 42];
  const natural = widths.reduce((s, w) => s + w, 0);
  const penalty = 26;
  const gap = (width - natural - penalty) / (widths.length - 1);
  let out = '';
  let cx = x;
  widths.forEach((w, i) => {
    out += rect(cx, y, w, h, C.gilt, 3);
    if (i < widths.length - 1) {
      // A spring: a zig-zag across the glue.
      const g0 = cx + w + 4;
      const g1 = cx + w + gap - 4;
      const steps = 6;
      let d = `M${r1(g0)},${r1(y + h / 2)}`;
      for (let s = 1; s <= steps; s++) {
        const px = g0 + ((g1 - g0) * s) / steps;
        const py = s === steps ? y + h / 2 : y + (s % 2 ? 3 : h - 3);
        d += ` L${r1(px)},${r1(py)}`;
      }
      out += `<path d="${d}" stroke="${C.gilt}" stroke-width="2" fill="none" stroke-linejoin="round" stroke-linecap="round"/>`;
    }
    cx += w + gap;
  });
  // The flagged penalty: a hyphen at the break and a flag above it.
  const px = x + width - penalty + 8;
  out += rect(px, y + h / 2 - 2.5, 16, 5, C.gilt, 2);
  out += `<path d="M${r1(px + 8)},${r1(y - 8)} L${r1(px + 8)},${r1(y - 42)} L${r1(px + 32)},${r1(y - 34)} L${r1(px + 8)},${r1(y - 26)} Z" fill="${C.gilt}" stroke="${C.gilt}" stroke-width="2" stroke-linejoin="round"/>`;
  // Bracket under the line: the measure it was justified to.
  out += `<path d="M${r1(x)},${r1(y + h + 12)} L${r1(x)},${r1(y + h + 20)} L${r1(x + width)},${r1(y + h + 20)} L${r1(x + width)},${r1(y + h + 12)}" stroke="${C.giltSoft}" stroke-width="2" fill="none"/>`;
  return out;
}

/** A display numeral "1" as a single path, `h` units tall. */
function numeralOne(x: number, y: number, h: number, fill: string): string {
  const u = h / 10;
  const d = [
    [3.2, 0], [5.6, 0], [5.6, 8.9], [7.4, 8.9], [7.4, 10], [1.6, 10], [1.6, 8.9], [3.4, 8.9], [3.4, 2.2], [1.4, 3.1], [1.0, 2.1],
  ].map(([px, py], i) => `${i ? 'L' : 'M'}${r1(x + px! * u)},${r1(y + py! * u)}`).join(' ');
  return `<path d="${d} Z" fill="${fill}"/>`;
}

/** The Arabic-Indic numeral "١" as a single path, `h` units tall, in a box
 *  as wide as {@link numeralOne}'s: a stroke heavier at its head, leaning a
 *  little, as Kufi and Naskh faces draw it. */
function numeralArabicOne(x: number, y: number, h: number, fill: string): string {
  const u = h / 10;
  const p = (px: number, py: number) => `${r1(x + px * u)},${r1(y + py * u)}`;
  return `<path d="M${p(2.5, 0.7)} C${p(3.2, 0)} ${p(4.5, -0.1)} ${p(5.1, 0.5)} L${p(6.3, 9.7)} C${p(5.9, 10.1)} ${p(5.2, 10.1)} ${p(4.9, 9.8)} L${p(2.6, 1.7)} C${p(2.4, 1.3)} ${p(2.3, 1)} ${p(2.5, 0.7)} Z" fill="${fill}"/>`;
}

const COVER_ARIA = byLang(
  'An open spread drawn the way the engine sees it: justified lines of word boxes on a baseline grid, a chapter band, a floated figure and one line opened into boxes, glue and a penalty',
  'Un pliego abierto dibujado como lo ve el motor: líneas justificadas de cajas de palabra sobre una rejilla de línea base, una banda de capítulo, una figura flotante y una línea abierta en cajas, gomas y una penalización',
  '按引擎眼中的样子画出的一个跨页：基线网格上由词块组成的两端对齐的行、一条章首色带、一幅浮动图，以及拆成盒子、粘连和惩罚值的一行',
  'Un plec obert dibuixat tal com el veu el motor: línies justificades de caixes de paraula sobre una retícula de línia de base, una banda de capítol, una figura flotant i una línia oberta en caixes, gomes i una penalització',
  'صفحتان متقابلتان مرسومتان كما يراهما المحرّك، تُقرآن من اليمين إلى اليسار: أسطر مضبوطة من صناديق الكلمات على شبكة خطوط القاعدة، وشريط فصل، وشكل عائم، وسطر مفتوح على صناديق ومسافات مرنة وجزاء',
  'エンジンの目で描いた見開き：ベースライングリッドに乗る、語のボックスを並べた両端そろえの行、章扉の帯、フロートした図、そしてボックスとグルーとペナルティに分けた一行',
  'Uma página dupla aberta desenhada como o motor a vê: linhas justificadas de caixas de palavra sobre uma grade de linhas de base, uma faixa de capítulo, uma figura flutuante e uma linha aberta em caixas, colas e uma penalidade',
  'Une double page ouverte dessinée comme le moteur la voit : des lignes justifiées de boîtes de mots sur une grille de ligne de base, un bandeau de chapitre, une figure flottante et une ligne ouverte en boîtes, ressorts et une pénalité',
  'Eine aufgeschlagene Doppelseite, so gezeichnet, wie die Engine sie sieht: Zeilen im Blocksatz aus Wortboxen auf einem Grundlinienraster, ein Kapitelband, eine gleitende Abbildung und eine Zeile, aufgelöst in Boxen, Leim und einen Strafpunkt',
  'Una doppia pagina aperta disegnata come la vede il motore: righe giustificate di scatole di parole su una griglia della linea di base, una fascia di capitolo, una figura flottante e una riga aperta in scatole, colle e una penalità',
  'Ένα ανοιχτό δισέλιδο σχεδιασμένο όπως το βλέπει η μηχανή: γραμμές με πλήρη στοίχιση από κουτιά λέξεων πάνω σε πλέγμα γραμμών βάσης, μια ταινία κεφαλαίου, μια κινητή εικόνα και μια γραμμή ανοιγμένη σε κουτιά, ελαστικά διαστήματα και μια ποινή',
  'Раскрытый разворот, каким его видит движок: выключенные строки из боксов слов на сетке базовых линий, плашка главы, вынесенный рисунок и одна строка, разложенная на боксы, клей и штраф',
);

/** The cover art of an edition. The Arabic edition's spread is the mirror
 *  image of the others', as a right-bound book opens: the chapter opener on
 *  the right-hand page, its columns and the model line read from the right,
 *  and its numeral an Arabic-Indic ١. */
export function coverArtSvg(lang: GuideLang): string {
  const rtl = lang === 'ar';
  const rand = prng(1983);
  const ariaLabel = COVER_ARIA[lang];

  const pitch = 11;
  let grid = '';
  for (let y = 38; y < COVER_VH; y += pitch) grid += rect(0, y + 5, COVER_VW, 0.8, C.grid);

  // The spread: two 210 × 280 pages at 2.2 units per millimetre.
  const pw = 462;
  const ph = 616;
  const sx = (COVER_VW - 2 * pw) / 2;
  const sy = 92;
  const margin = { top: 53, bottom: 48, inner: 44, outer: 44 };
  const colW = (pw - margin.inner - margin.outer - 20) / 2;

  let pages = '';
  pages += `<rect x="${sx}" y="${sy}" width="${2 * pw}" height="${ph}" fill="${C.page}" stroke="${C.pageEdge}" stroke-width="1.2"/>`;
  pages += `<path d="M${sx + pw},${sy} L${sx + pw},${sy + ph}" stroke="${C.pageEdge}" stroke-width="1.2"/>`;

  // Verso: a chapter opener — a blue band with the title bars and the big
  // numeral block, then two columns of text.
  const vx = sx + margin.outer;
  const bandH = 150;
  pages += rect(sx, sy, pw, bandH, C.blue);
  pages += rect(vx, sy + 34, 60, 4, C.white, 1);
  pages += rect(vx, sy + 52, 220, 16, C.white, 2);
  pages += rect(vx, sy + 74, 150, 16, C.white, 2);
  pages += rect(vx, sy + 104, 250, 5, C.blueSoft, 1);
  pages += rect(vx, sy + 115, 210, 5, C.blueSoft, 1);
  const numeralX = sx + pw - margin.inner - 80;
  if (!rtl) pages += numeralOne(numeralX, sy + 22, 96, C.white);
  pages += rect(sx, sy + bandH, pw, 4, C.night);
  const vTop = sy + bandH + 24;
  pages += column(rand, { x: vx, top: vTop, bottom: sy + ph - margin.bottom, width: colW, pitch }, C.word);
  pages += column(rand, { x: vx + colW + 20, top: vTop, bottom: sy + ph - margin.bottom, width: colW, pitch }, C.word);

  // Recto: a figure floated to the head of the first column, a pull quote
  // rule in the second, the text around them — and the model line.
  const rx = sx + pw + margin.inner;
  const rTop = sy + margin.top;
  const figH = 132;
  pages += rect(rx, rTop, colW, figH, C.wordSoft, 2);
  // A small chart inside the figure: bars rising to a gilt one.
  [0.35, 0.55, 0.42, 0.7, 0.95].forEach((v, i) => {
    const bw = 18;
    const bx = rx + 16 + i * (bw + 9);
    const bh = (figH - 40) * v;
    pages += rect(bx, rTop + figH - 22 - bh, bw, bh, i === 4 ? C.gilt : C.blueSoft, 1.5);
  });
  pages += rect(rx, rTop + figH + 8, colW * 0.8, 4, C.giltSoft, 1);
  pages += column(rand, { x: rx, top: rTop + figH + 26, bottom: sy + ph - margin.bottom, width: colW, pitch }, C.word);
  const qx = rx + colW + 20;
  pages += column(rand, { x: qx, top: rTop, bottom: rTop + 150, width: colW, pitch }, C.word);
  pages += rect(qx, rTop + 162, colW, 3, C.vermilion);
  pages += rect(qx, rTop + 176, colW * 0.92, 9, C.vermilion, 2);
  pages += rect(qx, rTop + 190, colW * 0.7, 9, C.vermilion, 2);
  pages += column(rand, { x: qx, top: rTop + 218, bottom: sy + ph - margin.bottom, width: colW, pitch }, C.word);

  // The model line, lifted out of the recto and drawn at a larger scale
  // across the gutter of the spread.
  const mw = 470;
  const mx = sx + pw - mw / 2;
  const my = sy + ph - 190;
  const model = `<rect x="${mx - 26}" y="${my - 66}" width="${mw + 52}" height="136" rx="8" fill="${C.night}" stroke="${C.gilt}" stroke-width="2.4"/>${modelLine(mx, my, mw)}`;

  const art = `${grid}
  ${pages}
  ${cropMarks(sx, sy, 2 * pw, ph)}
  ${model}`;
  // Mirrored, the numeral is drawn upright at its mirrored place.
  const body = rtl
    ? `<g transform="matrix(-1 0 0 1 ${COVER_VW} 0)">${art}</g>${numeralArabicOne(COVER_VW - numeralX - 7.4 * 9.6, sy + 22, 96, C.white)}`
    : art;
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${COVER_VW} ${COVER_VH}" role="img" aria-label="${ariaLabel}">
  <rect width="${COVER_VW}" height="${COVER_VH}" fill="${C.night}"/>
  ${body}
</svg>`;
}

/** Size of the vertical editions' cover art (Chinese, Japanese) in SVG
 *  units: 148 × 286 mm (the sheet's height with 3 mm of bleed at head and
 *  foot, from the left bleed to the title strip) at 5 units per
 *  millimetre. */
export const COVER_ZH_VW = 740;
export const COVER_ZH_VH = 1430;

/** The vertical cover art's label, and the indent its paragraphs open
 *  with (in cells): two characters in Chinese, one in Japanese. */
const VERTICAL_COVER: Partial<Record<GuideLang, { aria: string; indent: number }>> = {
  'zh-Hans': { aria: '按引擎眼中的样子画出的一页竖排书页：上下两栏里由字格组成的竖行、页面右侧的章首色带、一幅浮动图，以及拆成盒子、粘连和惩罚值的一行', indent: 2 },
  ja: { aria: 'エンジンの目で描いた縦組みの一ページ：上下二段に並ぶ升目の縦行、ページ右端を走る章扉の帯、フロートした図、そしてボックスとグルーとペナルティに分けた一行', indent: 1 },
};

/** One vertical line of Chinese drawn in its flow frame: square cells, now
 *  and then a Latin word turned sideways (a longer, thinner box), and a
 *  paragraph's last line ending short. */
function cellLine(rand: () => number, x: number, y: number, length: number, o: { indent: number; last: boolean; fill: string }): string {
  const cell = 9;
  const pitch = 10.5;
  const end = x + (o.last ? length * (0.25 + rand() * 0.55) : length);
  let out = '';
  let cx = x + o.indent * pitch;
  while (cx + cell <= end) {
    if (rand() < 0.035 && cx + 40 < end) {
      const w = 18 + Math.floor(rand() * 20);
      out += rect(cx + 1, y + 1.5, w, cell - 3, o.fill, 1);
      cx += w + 4;
      continue;
    }
    out += rect(cx, y, cell, cell, o.fill, 1);
    cx += pitch;
  }
  return out;
}

/** A tier of vertical lines, paragraph by paragraph, in the flow frame,
 *  each paragraph indented `indent` cells. */
function tier(rand: () => number, x: number, length: number, top: number, bottom: number, fill: string, indent = 2): string {
  let out = '';
  let left = 2 + Math.floor(rand() * 6);
  let first = true;
  for (let y = top; y + 9 <= bottom; y += 16) {
    out += cellLine(rand, x, y, length, { indent: first ? indent : 0, last: left === 1, fill });
    left--;
    first = false;
    if (left === 0) {
      left = 2 + Math.floor(rand() * 7);
      first = true;
    }
  }
  return out;
}

/** The model line stood on end: a column of gilt character boxes with glue
 *  springs between them and the flagged penalty at its foot, bracketed by
 *  the measure it was justified to. */
function modelColumn(x: number, y: number, length: number): string {
  const w = 30;
  const boxes = [44, 44, 44, 44, 44, 44];
  const penalty = 24;
  const natural = boxes.reduce((s, b) => s + b, 0);
  const gap = (length - natural - penalty) / boxes.length;
  let out = '';
  let cy = y;
  boxes.forEach((h, i) => {
    out += rect(x, cy, w, h, C.gilt, 3);
    const g0 = cy + h + 4;
    const g1 = cy + h + gap - 4;
    if (i < boxes.length) {
      let d = `M${r1(x + w / 2)},${r1(g0)}`;
      const steps = 6;
      for (let s = 1; s <= steps; s++) {
        const py = g0 + ((g1 - g0) * s) / steps;
        const px = s === steps ? x + w / 2 : x + (s % 2 ? 4 : w - 4);
        d += ` L${r1(px)},${r1(py)}`;
      }
      out += `<path d="${d}" stroke="${C.gilt}" stroke-width="2" fill="none" stroke-linejoin="round" stroke-linecap="round"/>`;
    }
    cy += h + gap;
  });
  // The penalty at the break, a flag beside it.
  const py = y + length - penalty + 4;
  out += rect(x + w / 2 - 2.5, py, 5, 16, C.gilt, 2);
  out += `<path d="M${r1(x + w + 8)},${r1(py + 8)} L${r1(x + w + 42)},${r1(py + 8)} L${r1(x + w + 34)},${r1(py + 32)} L${r1(x + w + 26)},${r1(py + 8)} Z" fill="${C.gilt}" stroke="${C.gilt}" stroke-width="2" stroke-linejoin="round"/>`;
  out += `<path d="M${r1(x - 12)},${r1(y)} L${r1(x - 20)},${r1(y)} L${r1(x - 20)},${r1(y + length)} L${r1(x - 12)},${r1(y + length)}" stroke="${C.giltSoft}" stroke-width="2" fill="none"/>`;
  return out;
}

/** A vertical edition's cover art (Chinese, Japanese): one vertical page
 *  of the book as the engine lays it out — the flow drawn in its own frame
 *  and turned a quarter turn clockwise onto the sheet, so its lines stand
 *  as columns read from the right, the chapter band runs down the right
 *  edge and the two tiers are stacked — with one column opened into
 *  Knuth-Plass boxes, glue and a flagged penalty, and crop marks at the
 *  trim. */
export function coverArtVerticalSvg(lang: GuideLang = 'zh-Hans'): string {
  const { aria, indent } = VERTICAL_COVER[lang] ?? VERTICAL_COVER['zh-Hans']!;
  const rand = prng(1983);
  const W = COVER_ZH_VW;
  const H = COVER_ZH_VH;

  let grid = '';
  for (let x = W - 30; x > 0; x -= 11) grid += rect(x, 0, 0.8, H, C.grid);

  // The page, 210 × 280 mm at 3 units per millimetre, drawn in its flow
  // frame: 840 along the lines (down the sheet) by 630 across them.
  const FW = 840;
  const FH = 630;
  const px = 55;
  const py = 250;
  const m = { head: 72, foot: 66, side: 60 };
  let flow = rect(0, 0, FW, FH, C.page) + `<rect width="${FW}" height="${FH}" fill="none" stroke="${C.pageEdge}" stroke-width="1.2"/>`;
  // The chapter band (the sheet's right edge), its kicker, rule, title
  // cells and lead, and the numeral's seal at the foot of the band.
  const band = 232;
  flow += rect(0, 0, FW, band, C.blue);
  flow += rect(m.head, m.side, 110, 9, C.white, 1);
  flow += rect(m.head, m.side + 18, 60, 3, C.white, 1);
  for (let i = 0; i < 9; i++) flow += rect(m.head + i * 28, m.side + 32, 24, 24, C.white, 2);
  for (let i = 0; i < 5; i++) flow += rect(m.head + i * 28, m.side + 60, 24, 24, C.white, 2);
  flow += cellLine(rand, m.head, m.side + 104, 440, { indent: 0, last: false, fill: C.blueSoft });
  flow += cellLine(rand, m.head, m.side + 122, 440, { indent: 0, last: true, fill: C.blueSoft });
  flow += rect(FW - m.foot - 96, m.side, 96, 96, C.white, 4);
  flow += rect(FW - m.foot - 96 + 44, m.side + 20, 8, 56, C.blue, 2);
  flow += rect(0, band, FW, 4, C.night);
  // Two tiers of text; a figure floated to the head of the lower tier and
  // a pull quote in the upper one.
  const gutter = 38;
  const tierLen = (FW - m.head - m.foot - gutter) / 2;
  const t1 = m.head;
  const t2 = m.head + tierLen + gutter;
  const top = band + 24;
  const bottom = FH - m.side;
  flow += tier(rand, t1, tierLen, top, top + 150, C.word, indent);
  flow += rect(t1, top + 160, tierLen, 3, C.vermilion);
  flow += rect(t1, top + 172, tierLen * 0.9, 12, C.vermilion, 2);
  flow += rect(t1, top + 190, tierLen * 0.6, 12, C.vermilion, 2);
  flow += tier(rand, t1, tierLen, top + 216, bottom, C.word, indent);
  const figW = 130;
  flow += rect(t2, top, tierLen, figW, C.wordSoft, 2);
  // Bars that stand upright on the sheet: they grow up the flow's x.
  [0.35, 0.55, 0.42, 0.7, 0.95].forEach((v, i) => {
    const bw = 16;
    const len = (tierLen - 50) * v;
    flow += rect(t2 + tierLen - 22 - len, top + 14 + i * (bw + 7), len, bw, i === 4 ? C.gilt : C.blueSoft, 1.5);
  });
  flow += rect(t2, top + figW + 8, tierLen * 0.7, 4, C.giltSoft, 1);
  flow += tier(rand, t2, tierLen, top + figW + 26, bottom, C.word, indent);

  const pageW = FH;
  const pageH = FW;
  const turned = `<g transform="translate(${px + pageW},${py}) rotate(90)">${flow}</g>`;

  // The model column, lifted out of the page at a larger scale, over its
  // left edge.
  const mx = 50;
  const my = 740;
  const ml = 520;
  const model = `<rect x="${mx - 30}" y="${my - 26}" width="${30 + 30 + 72}" height="${ml + 52}" rx="8" fill="${C.night}" stroke="${C.gilt}" stroke-width="2.4"/>${modelColumn(mx + 6, my, ml)}`;

  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${W} ${H}" role="img" aria-label="${aria}">
  <rect width="${W}" height="${H}" fill="${C.night}"/>
  ${grid}
  ${turned}
  ${cropMarks(px, py, pageW, pageH)}
  ${model}
</svg>`;
}

/** A preview of the guide's cover for the preset picker (the built-in preset
 *  has no bundle `thumbnail.jpg`): the artwork over the night ground with the
 *  title and its gilt rule, on a 210 × 280 page. System fonts only — an SVG
 *  shown as an image cannot load web fonts. */
export function coverThumbnailSvg(): string {
  const artH = 168;
  const art = coverArtSvg('en')
    .replace('<svg xmlns="http://www.w3.org/2000/svg"', `<svg x="-3" y="-3" width="216" height="${artH}"`)
    .replace(/ role="img" aria-label="[^"]*"/, '');
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 210 280">
  <rect width="210" height="280" fill="${C.night}"/>
  ${art}
  <text x="20" y="${artH + 30}" font-family="Georgia, 'Times New Roman', serif" font-size="40" font-weight="700" fill="${C.white}">Postext</text>
  <rect x="20" y="${artH + 40}" width="34" height="1.6" fill="${C.gilt}"/>
</svg>`;
}
