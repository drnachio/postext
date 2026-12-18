// A diagram's drawing (#1958): its paths and words as the items every
// painter draws (canvas paths, the PDF's vector converter, inline SVG),
// built once with their SVG beside them.
import type { ScoreItem, ScoreSystem } from '../../music/types.js';

export interface StrokePaint {
  fill?: string | null;
  stroke?: string | null;
  width?: number;
  dash?: number[] | null;
  cap?: 'butt' | 'round' | 'square';
  join?: 'miter' | 'round' | 'bevel';
  opacity?: number;
}

export interface TextPaint {
  size: number;
  color: string;
  weight?: number;
  italic?: boolean;
  anchor?: 'start' | 'middle' | 'end';
  family?: string;
}

const esc = (s: string): string => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
const num = (n: number): string => (Math.round(n * 100) / 100).toString();

/** Quote a family for a `font-family` list. */
function familyList(family: string): string {
  return family.split(',').map((f) => {
    const t = f.trim().replace(/^["']|["']$/g, '');
    return /^[\w-]+$/.test(t) ? t : `'${t.replace(/'/g, '')}'`;
  }).join(', ');
}

export class Drawing {
  readonly items: ScoreItem[] = [];
  private readonly parts: string[] = [];

  /** Steps opened and not yet closed (#1971). */
  private openSteps = 0;

  constructor(readonly family: string) {}

  /** Start step `n` of a drawing shown step by step (#1971): what is drawn
   *  from here on is inside it, and inside every step opened before it, so
   *  hiding a step hides the ones after it too. The items are not changed. */
  beginStep(n: number): void {
    this.parts.push(`<g data-pt-step="${n}">`);
    this.openSteps++;
  }

  /** Close every step opened. */
  endSteps(): void {
    while (this.openSteps > 0) {
      this.parts.push('</g>');
      this.openSteps--;
    }
  }

  /** A path, filled and/or stroked. */
  path(d: string, p: StrokePaint): void {
    if (d === '') return;
    const opacity = p.opacity !== undefined && p.opacity < 1 ? p.opacity : undefined;
    if (p.fill) {
      this.items.push({ type: 'path', d, fill: true, color: p.fill, ...(opacity !== undefined ? { opacity } : {}) });
    }
    if (p.stroke && (p.width ?? 1) > 0) {
      this.items.push({
        type: 'path', d, fill: false, color: p.stroke, strokeWidth: p.width ?? 1,
        ...(p.cap ? { lineCap: p.cap } : {}),
        ...(p.join ? { lineJoin: p.join } : {}),
        ...(p.dash && p.dash.length > 0 ? { dash: p.dash } : {}),
        ...(opacity !== undefined ? { opacity } : {}),
      });
    }
    const attrs = [
      `d="${d}"`,
      `fill="${p.fill ?? 'none'}"`,
      p.stroke && (p.width ?? 1) > 0 ? `stroke="${p.stroke}" stroke-width="${num(p.width ?? 1)}"` : '',
      p.stroke && p.cap ? `stroke-linecap="${p.cap}"` : '',
      p.stroke && p.join ? `stroke-linejoin="${p.join}"` : '',
      p.stroke && p.dash && p.dash.length > 0 ? `stroke-dasharray="${p.dash.map(num).join(' ')}"` : '',
      opacity !== undefined ? `opacity="${num(opacity)}"` : '',
    ].filter(Boolean).join(' ');
    this.parts.push(`<path ${attrs}/>`);
  }

  /** One line of words, its baseline at `y`. */
  text(x: number, y: number, text: string, t: TextPaint): void {
    if (text.trim() === '') return;
    const anchor = t.anchor === 'middle' || t.anchor === 'end' ? t.anchor : undefined;
    const weight = t.weight ?? 400;
    this.items.push({
      type: 'text', x, y, text, sizePx: t.size, bold: weight >= 600, italic: t.italic ?? false,
      color: t.color, weight,
      ...(t.family && t.family !== this.family ? { family: t.family } : {}),
      ...(anchor ? { anchor } : {}),
    });
    const attrs = [
      `x="${num(x)}"`, `y="${num(y)}"`,
      `font-family="${familyList(t.family ?? this.family)}"`,
      `font-size="${num(t.size)}"`,
      weight !== 400 ? `font-weight="${weight}"` : '',
      t.italic ? 'font-style="italic"' : '',
      `fill="${t.color}"`,
      anchor ? `text-anchor="${anchor}"` : '',
    ].filter(Boolean).join(' ');
    this.parts.push(`<text ${attrs}>${esc(text)}</text>`);
  }

  /** The drawing as a system the painters place: `width` × `height` px,
   *  its SVG named by `title` and `desc` for screen readers. */
  toSystem(width: number, height: number, title?: string, desc?: string): ScoreSystem {
    const head = [title ? `<title>${esc(title)}</title>` : '', desc ? `<desc>${esc(desc)}</desc>` : ''].join('');
    this.endSteps();
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${num(width)}" height="${num(height)}" viewBox="0 0 ${num(width)} ${num(height)}">${head}${this.parts.join('')}</svg>`;
    return { widthPx: width, heightPx: height, items: this.items, svg, textFont: this.family };
  }
}

// ------------------------------------------------------------ geometry

export interface Pt {
  x: number;
  y: number;
}

export const f = num;

/** A rectangle, its corners rounded by `r`. */
export function rectPath(x: number, y: number, w: number, h: number, r = 0): string {
  const rr = Math.max(0, Math.min(r, w / 2, h / 2));
  if (rr <= 0.01) return `M${f(x)} ${f(y)}H${f(x + w)}V${f(y + h)}H${f(x)}Z`;
  return `M${f(x + rr)} ${f(y)}H${f(x + w - rr)}A${f(rr)} ${f(rr)} 0 0 1 ${f(x + w)} ${f(y + rr)}V${f(y + h - rr)}A${f(rr)} ${f(rr)} 0 0 1 ${f(x + w - rr)} ${f(y + h)}H${f(x + rr)}A${f(rr)} ${f(rr)} 0 0 1 ${f(x)} ${f(y + h - rr)}V${f(y + rr)}A${f(rr)} ${f(rr)} 0 0 1 ${f(x + rr)} ${f(y)}Z`;
}

/** An ellipse through four cubic arcs. */
export function ellipsePath(cx: number, cy: number, rx: number, ry: number): string {
  const k = 0.5522847498;
  return `M${f(cx - rx)} ${f(cy)}C${f(cx - rx)} ${f(cy - ry * k)} ${f(cx - rx * k)} ${f(cy - ry)} ${f(cx)} ${f(cy - ry)}`
    + `C${f(cx + rx * k)} ${f(cy - ry)} ${f(cx + rx)} ${f(cy - ry * k)} ${f(cx + rx)} ${f(cy)}`
    + `C${f(cx + rx)} ${f(cy + ry * k)} ${f(cx + rx * k)} ${f(cy + ry)} ${f(cx)} ${f(cy + ry)}`
    + `C${f(cx - rx * k)} ${f(cy + ry)} ${f(cx - rx)} ${f(cy + ry * k)} ${f(cx - rx)} ${f(cy)}Z`;
}

export function polygonPath(points: readonly Pt[]): string {
  return points.map((p, i) => `${i === 0 ? 'M' : 'L'}${f(p.x)} ${f(p.y)}`).join('') + 'Z';
}

export function polylinePath(points: readonly Pt[]): string {
  return points.map((p, i) => `${i === 0 ? 'M' : 'L'}${f(p.x)} ${f(p.y)}`).join('');
}

/** A deterministic hand-drawn wobble (#1958 `sketch`): each straight leg
 *  of `points` bowed a little and drawn twice, seeded by `seed`. */
export function sketchPath(points: readonly Pt[], closed: boolean, seed: number, amount: number): string {
  let s = seed >>> 0 || 1;
  const rnd = () => {
    s = (s * 1664525 + 1013904223) >>> 0;
    return (s / 0xffffffff) * 2 - 1;
  };
  const pts = closed ? [...points, points[0]!] : [...points];
  let d = '';
  for (let pass = 0; pass < 2; pass++) {
    for (let i = 0; i + 1 < pts.length; i++) {
      const a = pts[i]!;
      const b = pts[i + 1]!;
      const len = Math.hypot(b.x - a.x, b.y - a.y);
      const j = Math.min(amount, len * 0.04);
      const nx = -(b.y - a.y) / (len || 1);
      const ny = (b.x - a.x) / (len || 1);
      const bow = rnd() * j * 1.5;
      const cx = (a.x + b.x) / 2 + nx * bow;
      const cy = (a.y + b.y) / 2 + ny * bow;
      d += `M${f(a.x + rnd() * j)} ${f(a.y + rnd() * j)}Q${f(cx)} ${f(cy)} ${f(b.x + rnd() * j)} ${f(b.y + rnd() * j)}`;
    }
  }
  return d;
}

/** `system` with every stroke at least `floor` px wide (#2429), in its
 *  items and its SVG alike. */
export function thickenStrokes(system: ScoreSystem, floor: number): ScoreSystem {
  let thin = false;
  const items = system.items.map((it) => {
    if (it.type !== 'path' || it.fill || it.strokeWidth === undefined || it.strokeWidth >= floor) return it;
    thin = true;
    return { ...it, strokeWidth: floor };
  });
  if (!thin) return system;
  const svg = system.svg.replace(/stroke-width="([\d.]+)"/g, (m, w: string) => (Number(w) < floor ? `stroke-width="${num(floor)}"` : m));
  return { ...system, items, svg };
}
