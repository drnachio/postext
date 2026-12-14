// Data charts (#1958): pie, xy (bars and lines, upright or on their side)
// and quadrant charts, drawn at the width of their column in the book's
// fonts, numbers formatted in the document's language, series coloured
// from the chart palette.
import type { PieModel, QuadrantModel, XyChartModel } from '../model.js';
import { setText, type TextFace } from '../text.js';
import { Drawing, ellipsePath, f, rectPath } from './drawing.js';
import { drawLines, paintGround, warnOnce, type PaintContext } from './graph.js';
import { tintHex } from '../style.js';

export interface ChartContext extends PaintContext {
  /** Width the chart is drawn at, px. */
  width: number;
  lang?: string;
}

type Out = { drawing: Drawing; width: number; height: number };

/** A share as the language writes a percentage (52%, 52 %, ٪52). */
function pct(share: number, lang: string | undefined, digits: number): string {
  try {
    return new Intl.NumberFormat(lang || 'en', { style: 'percent', maximumFractionDigits: digits }).format(share);
  } catch {
    return `${(share * 100).toFixed(digits)}%`;
  }
}

export function fmt(n: number, lang: string | undefined, digits = 2): string {
  try {
    return new Intl.NumberFormat(lang || 'en', { maximumFractionDigits: digits }).format(n);
  } catch {
    return String(Math.round(n * 100) / 100);
  }
}

/** Black or white, whichever reads on `hex`. */
export function onColor(hex: string): string {
  const m = /^#?([0-9a-f]{6})$/i.exec(hex);
  if (!m) return '#000000';
  const n = parseInt(m[1]!, 16);
  const l = (0.2126 * ((n >> 16) & 255) + 0.7152 * ((n >> 8) & 255) + 0.0722 * (n & 255)) / 255;
  return l > 0.55 ? '#1a1a1a' : '#ffffff';
}

export const colorAt = (ctx: ChartContext, i: number): string => ctx.style.palette[i % ctx.style.palette.length] ?? ctx.style.text;

export function head(ctx: ChartContext, dr: Drawing, title: string | undefined, W: number, top: number): number {
  if (!title) return top;
  const st = ctx.style;
  const face: TextFace = { family: st.font.family, size: st.font.titleSize, weight: st.font.titleWeight };
  const t = setText(title, face, W, ctx.measure);
  drawLines(dr, t, W / 2, top, 'middle', st.text, face);
  return top + t.height + st.font.size * 0.6;
}

export function paintPie(model: PieModel, ctx: ChartContext): Out {
  const st = ctx.style;
  const fs = st.font.size;
  const labelFace: TextFace = { family: st.font.family, size: st.font.labelSize, weight: st.font.weight };
  const slices = model.slices.filter((s) => s.value > 0);
  if (slices.length === 0) warnOnce(ctx, { kind: 'chartDataMissing' });
  const total = slices.reduce((a, s) => a + s.value, 0) || 1;
  const legend = slices.map((s) => setText(model.showData ? `${s.label} [${fmt(s.value, ctx.lang)}]` : s.label, labelFace, st.node.maxWidth, ctx.measure));
  const legendW = Math.max(0, ...legend.map((t) => t.width)) + fs * 1.6;
  const D = Math.max(fs * 6, Math.min(ctx.width - legendW - fs * 3, fs * 14));
  const W = Math.min(ctx.width, D + legendW + fs * 3);
  const titleH = model.title ? setText(model.title, { ...labelFace, size: st.font.titleSize }, W, ctx.measure).height + fs * 0.6 : 0;
  const legendH = legend.reduce((a, t) => a + Math.max(t.height, fs * 1.1) + fs * 0.25, 0);
  const H = titleH + Math.max(D, legendH) + fs;
  const dr = new Drawing(st.font.family);
  paintGround(dr, st, W, H);
  const top = head(ctx, dr, model.title, W, fs * 0.3);
  const cx = fs + D / 2;
  const cy = top + D / 2;
  const r = D / 2;
  let a0 = -Math.PI / 2;
  const paper = st.edge.labelBackground ?? st.background ?? '#ffffff';
  slices.forEach((s, i) => {
    const share = s.value / total;
    const a1 = a0 + share * Math.PI * 2;
    const color = colorAt(ctx, i);
    if (share >= 0.9999) {
      dr.path(ellipsePath(cx, cy, r, r), { fill: color, stroke: paper, width: st.node.strokeWidth });
    } else {
      const large = a1 - a0 > Math.PI ? 1 : 0;
      const d = `M${f(cx)} ${f(cy)}L${f(cx + r * Math.cos(a0))} ${f(cy + r * Math.sin(a0))}A${f(r)} ${f(r)} 0 ${large} 1 ${f(cx + r * Math.cos(a1))} ${f(cy + r * Math.sin(a1))}Z`;
      dr.path(d, { fill: color, stroke: paper, width: Math.max(0.5, st.node.strokeWidth), join: 'round' });
    }
    if (share >= 0.06) {
      const am = (a0 + a1) / 2;
      const lx = cx + r * 0.64 * Math.cos(am);
      const ly = cy + r * 0.64 * Math.sin(am);
      dr.text(lx, ly + labelFace.size * 0.35, pct(share, ctx.lang, share < 0.1 ? 1 : 0), { size: labelFace.size, color: onColor(color), anchor: 'middle', weight: st.font.titleWeight, family: st.font.family });
    }
    a0 = a1;
  });
  let ly = top + Math.max(0, (D - legendH) / 2);
  const lx = fs * 2 + D;
  legend.forEach((t, i) => {
    const sw = fs * 0.8;
    dr.path(rectPath(lx, ly + (Math.max(t.height, fs * 1.1) - sw) / 2, sw, sw, sw * 0.15), { fill: colorAt(ctx, i) });
    drawLines(dr, t, lx + sw + fs * 0.45, ly + (Math.max(t.height, fs * 1.1) - t.height) / 2, 'start', st.text, labelFace);
    ly += Math.max(t.height, fs * 1.1) + fs * 0.25;
  });
  return { drawing: dr, width: W, height: H };
}

/** Round tick steps (1, 2, 2.5, 5 × 10ⁿ) for about `n` ticks over a range. */
export function niceTicks(lo: number, hi: number, n = 5): number[] {
  if (!(hi > lo)) return [lo];
  const raw = (hi - lo) / n;
  const p = 10 ** Math.floor(Math.log10(raw));
  const step = [1, 2, 2.5, 5, 10].map((m) => m * p).find((s) => s >= raw) ?? raw;
  const out: number[] = [];
  // `+ 0` turns a -0 into 0, which would print as "-0".
  for (let v = Math.ceil(lo / step - 1e-9) * step; v <= hi + step * 1e-6; v += step) out.push(Math.round(v / step) * step + 0);
  return out;
}

export function paintXyChart(model: XyChartModel, ctx: ChartContext): Out {
  const st = ctx.style;
  const fs = st.font.size;
  const labelFace: TextFace = { family: st.font.family, size: st.font.labelSize, weight: st.font.weight };
  const values = model.series.flatMap((s) => s.values);
  if (values.length === 0) warnOnce(ctx, { kind: 'chartDataMissing' });
  const n = Math.max(model.categories?.length ?? 0, ...model.series.map((s) => s.values.length), 1);
  const cats = model.categories ?? Array.from({ length: n }, (_, i) => (model.xRange ? fmt(model.xRange[0] + ((model.xRange[1] - model.xRange[0]) * i) / Math.max(1, n - 1), ctx.lang) : String(i + 1)));
  let lo = model.yRange?.[0] ?? Math.min(0, ...values);
  let hi = model.yRange?.[1] ?? Math.max(0, ...values);
  if (!(hi > lo)) hi = lo + 1;
  const ticks = model.yRange ? niceTicks(lo, hi) : niceTicks(lo, hi);
  if (!model.yRange) { lo = Math.min(lo, ticks[0]!); hi = Math.max(hi, ticks[ticks.length - 1]!); }
  const tickLabels = ticks.map((v) => fmt(v, ctx.lang));
  const tickW = Math.max(...tickLabels.map((t) => ctx.measure(t, labelFace)));
  const catW = Math.max(...cats.map((c) => ctx.measure(c, labelFace)));
  const W = ctx.width;
  const dr = new Drawing(st.font.family);
  const titleH = model.title ? setText(model.title, { ...labelFace, size: st.font.titleSize }, W, ctx.measure).height + fs * 0.6 : 0;
  const yTitleW = model.yTitle ? labelFace.size * 1.6 : 0;
  const xTitleH = model.xTitle ? labelFace.size * 1.8 : 0;
  const horizontal = model.horizontal;
  const valueAxisW = horizontal ? catW + fs * 0.6 : tickW + fs * 0.6;
  const plotX = fs * 0.4 + yTitleW + valueAxisW;
  const plotW = Math.max(fs * 6, W - plotX - fs);
  const plotH = Math.max(fs * 6, Math.min(plotW * 0.6, fs * 16));
  const rotateCats = !horizontal && catW > (plotW / n) * 0.9;
  const catBand = horizontal ? tickW : rotateCats ? catW * 0.75 : labelFace.size * 1.4;
  const legendSeries = model.series.filter((s) => s.label);
  const legendH = legendSeries.length > 1 ? labelFace.size * 2 : 0;
  // The value axis's title stands across the top of the plot: the box
  // holds its ascent (#2047).
  const topTitleH = (horizontal ? model.xTitle : model.yTitle) ? labelFace.size * 1.2 : 0;
  const H = titleH + topTitleH + plotH + catBand + (horizontal ? 0 : xTitleH) + (horizontal && model.yTitle ? labelFace.size * 1.8 : 0) + legendH + fs * 1.2;
  paintGround(dr, st, W, H);
  const top = head(ctx, dr, model.title, W, fs * 0.3);
  const plotY = top + fs * 0.3 + topTitleH;
  const valueToPx = (v: number) => (horizontal ? plotX + ((v - lo) / (hi - lo)) * plotW : plotY + plotH - ((v - lo) / (hi - lo)) * plotH);
  const grid = tintHex(st.text.startsWith('#') ? st.text : '#000000', 0.18);
  ticks.forEach((v, i) => {
    const p = valueToPx(v);
    if (horizontal) {
      dr.path(`M${f(p)} ${f(plotY)}V${f(plotY + plotH)}`, { stroke: grid, width: Math.max(0.4, st.edge.width * 0.6) });
      dr.text(p, plotY + plotH + labelFace.size * 1.2, tickLabels[i]!, { size: labelFace.size, color: st.text, anchor: 'middle', family: st.font.family });
    } else {
      dr.path(`M${f(plotX)} ${f(p)}H${f(plotX + plotW)}`, { stroke: grid, width: Math.max(0.4, st.edge.width * 0.6) });
      dr.text(plotX - fs * 0.4, p + labelFace.size * 0.35, tickLabels[i]!, { size: labelFace.size, color: st.text, anchor: 'end', family: st.font.family });
    }
  });
  // The axes.
  dr.path(`M${f(plotX)} ${f(plotY)}V${f(plotY + plotH)}H${f(plotX + plotW)}`, { stroke: st.edge.color, width: st.edge.width });
  const band = (horizontal ? plotH : plotW) / n;
  const bars = model.series.filter((s) => s.type === 'bar');
  const barW = (band * 0.72) / Math.max(1, bars.length);
  const zero = valueToPx(Math.max(lo, Math.min(hi, 0)));
  cats.forEach((c, i) => {
    const mid = (horizontal ? plotY : plotX) + band * (i + 0.5);
    if (horizontal) dr.text(plotX - fs * 0.4, mid + labelFace.size * 0.35, c, { size: labelFace.size, color: st.text, anchor: 'end', family: st.font.family });
    else dr.text(mid, plotY + plotH + labelFace.size * 1.2, c, { size: labelFace.size, color: st.text, anchor: 'middle', family: st.font.family });
  });
  model.series.forEach((s, si) => {
    const color = colorAt(ctx, si);
    if (s.type === 'bar') {
      const bi = bars.indexOf(s);
      s.values.forEach((v, i) => {
        const start = (horizontal ? plotY : plotX) + band * i + band * 0.14 + bi * barW;
        const p = valueToPx(v);
        if (horizontal) dr.path(rectPath(Math.min(zero, p), start, Math.abs(p - zero), barW * 0.94, 0), { fill: color });
        else dr.path(rectPath(start, Math.min(zero, p), barW * 0.94, Math.abs(p - zero), 0), { fill: color });
      });
    } else {
      const pts = s.values.map((v, i) => {
        const along = (horizontal ? plotY : plotX) + band * (i + 0.5);
        const p = valueToPx(v);
        return horizontal ? { x: p, y: along } : { x: along, y: p };
      });
      dr.path(pts.map((p, i) => `${i ? 'L' : 'M'}${f(p.x)} ${f(p.y)}`).join(''), { stroke: color, width: st.edge.width * 2, join: 'round', cap: 'round' });
      for (const p of pts) dr.path(ellipsePath(p.x, p.y, st.edge.width * 2.2, st.edge.width * 2.2), { fill: color });
    }
  });
  if (model.yTitle) {
    // Set across the top of the value axis: words turned on their side do
    // not read in every output.
    const ax = horizontal ? plotX + plotW / 2 : fs * 0.4;
    const ay = horizontal ? plotY + plotH + catBand + labelFace.size * 1.3 : plotY - labelFace.size * 0.4;
    if (!horizontal) dr.text(ax, ay, model.yTitle, { size: labelFace.size, color: st.text, family: st.font.family, weight: st.font.titleWeight });
    else dr.text(ax, ay, model.yTitle, { size: labelFace.size, color: st.text, family: st.font.family, weight: st.font.titleWeight, anchor: 'middle' });
  }
  if (model.xTitle) {
    const ty = horizontal ? plotY - labelFace.size * 0.4 : plotY + plotH + catBand + labelFace.size * 1.3;
    dr.text(horizontal ? fs * 0.4 : plotX + plotW / 2, ty, model.xTitle, { size: labelFace.size, color: st.text, family: st.font.family, weight: st.font.titleWeight, anchor: horizontal ? 'start' : 'middle' });
  }
  if (legendSeries.length > 1) {
    let lx = plotX;
    const ly = H - legendH + labelFace.size * 0.2;
    model.series.forEach((s, si) => {
      if (!s.label) return;
      const sw = labelFace.size * 0.8;
      dr.path(rectPath(lx, ly, sw, sw, 0), { fill: colorAt(ctx, si) });
      dr.text(lx + sw + labelFace.size * 0.4, ly + sw * 0.9, s.label, { size: labelFace.size, color: st.text, family: st.font.family });
      lx += sw + labelFace.size * 1.6 + ctx.measure(s.label, labelFace);
    });
  }
  return { drawing: dr, width: W, height: H };
}

export function paintQuadrant(model: QuadrantModel, ctx: ChartContext): Out {
  const st = ctx.style;
  const fs = st.font.size;
  const labelFace: TextFace = { family: st.font.family, size: st.font.labelSize, weight: st.font.weight };
  // The y axis's words stand level beside it: the plot starts after the
  // wider of them.
  const yWord = Math.max(0, ...[model.yLow, model.yHigh].filter((t): t is string => !!t).map((t) => ctx.measure(t, labelFace)));
  const x0 = Math.max(fs * 1.2, yWord + fs * 0.6);
  const S = Math.max(fs * 10, Math.min(ctx.width - x0 - fs * 1.2, fs * 22));
  const W = x0 + S + fs * 1.2;
  const titleH = model.title ? setText(model.title, { ...labelFace, size: st.font.titleSize }, W, ctx.measure).height + fs * 0.6 : 0;
  const H = titleH + S + fs * 3.2;
  const dr = new Drawing(st.font.family);
  paintGround(dr, st, W, H);
  const top = head(ctx, dr, model.title, W, fs * 0.3);
  const y0 = top + fs * 0.2;
  const half = S / 2;
  // Quadrant 1 is top right, then counter-clockwise, as Mermaid numbers them.
  const quads: Array<[number, number]> = [[x0 + half, y0], [x0, y0], [x0, y0 + half], [x0 + half, y0 + half]];
  quads.forEach(([qx, qy], i) => {
    dr.path(rectPath(qx, qy, half, half, 0), { fill: tintHex(colorAt(ctx, 0).startsWith('#') ? colorAt(ctx, 0) : '#2f4b7c', [0.16, 0.08, 0.04, 0.1][i]!), stroke: st.edge.labelBackground ?? '#ffffff', width: st.edge.width * 1.5 });
    const label = model.quadrants[i];
    if (label) {
      const t = setText(label, { ...labelFace, weight: st.font.titleWeight }, half - fs, ctx.measure);
      drawLines(dr, t, qx + half / 2, qy + fs * 0.5, 'middle', st.text, { ...labelFace, weight: st.font.titleWeight });
    }
  });
  dr.path(`M${f(x0)} ${f(y0 + S)}H${f(x0 + S)}M${f(x0)} ${f(y0)}V${f(y0 + S)}`, { stroke: st.edge.color, width: st.edge.width });
  if (model.xLow) dr.text(x0, y0 + S + labelFace.size * 1.3, model.xLow, { size: labelFace.size, color: st.text, family: st.font.family });
  if (model.xHigh) dr.text(x0 + S, y0 + S + labelFace.size * 1.3, model.xHigh, { size: labelFace.size, color: st.text, family: st.font.family, anchor: 'end' });
  if (model.yLow) dr.text(x0 - fs * 0.3, y0 + S, model.yLow, { size: labelFace.size, color: st.text, family: st.font.family, anchor: 'end' });
  if (model.yHigh) dr.text(x0 - fs * 0.3, y0 + labelFace.size, model.yHigh, { size: labelFace.size, color: st.text, family: st.font.family, anchor: 'end' });
  for (const p of model.points) {
    const px = x0 + Math.max(0, Math.min(1, p.x)) * S;
    const py = y0 + (1 - Math.max(0, Math.min(1, p.y))) * S;
    const k = p.classes.map((c) => st.classes[c]?.node).find(Boolean);
    dr.path(ellipsePath(px, py, fs * 0.32, fs * 0.32), { fill: k?.fill ?? st.edge.color, stroke: k?.stroke ?? st.edge.labelBackground ?? '#ffffff', width: st.edge.width });
    // The label stays inside the box (#2047): beside an edge it moves in,
    // and under a point at the top it is set below the point.
    const lw = ctx.measure(p.label, labelFace);
    const lx = Math.max(lw / 2, Math.min(W - lw / 2, px));
    const above = py - fs * 0.55;
    const ly = above - labelFace.size * 0.8 < 0 ? py + fs * 0.55 + labelFace.size * 0.8 : above;
    dr.text(lx, ly, p.label, { size: labelFace.size, color: st.text, anchor: 'middle', family: st.font.family });
  }
  return { drawing: dr, width: W, height: H };
}
