// Timelines (#1969): periods along a line with their events under them,
// coloured by section. When the periods do not fit across the column at a
// readable width, the line stands down the page instead: periods on the
// left of it, their events on the right.
import type { TimelineModel } from '../model.js';
import { setText, type TextFace } from '../text.js';
import { Drawing, ellipsePath, f, rectPath } from './drawing.js';
import { drawLines, paintGround } from './graph.js';
import { colorAt, head, onColor, type ChartContext } from './charts.js';
import { tintHex } from '../style.js';

type Out = { drawing: Drawing; width: number; height: number };

export function paintTimeline(model: TimelineModel, ctx: ChartContext, title?: string): Out {
  const st = ctx.style;
  const fs = st.font.size;
  const W = ctx.width;
  const n = Math.max(1, model.periods.length);
  const colW = (W - fs * 0.4) / n;
  return colW >= fs * 6.5 ? across(model, ctx, colW, title) : down(model, ctx, title);
}

/** The colour of a period: its section's, else its own place. */
const tone = (ctx: ChartContext, model: TimelineModel, i: number): string => colorAt(ctx, model.sections.length ? model.periods[i]!.section ?? 0 : i);

function across(model: TimelineModel, ctx: ChartContext, colW: number, title?: string): Out {
  const st = ctx.style;
  const fs = st.font.size;
  const W = ctx.width;
  const face: TextFace = { family: st.font.family, size: st.font.size, weight: st.font.titleWeight };
  const labelFace: TextFace = { family: st.font.family, size: st.font.labelSize, weight: st.font.weight };
  const sectionFace: TextFace = { ...labelFace, weight: st.font.titleWeight };
  const inner = colW - fs * 0.6;
  const padX = fs * 0.35;
  const periods = model.periods.map((p) => setText(p.label, face, inner - 2 * padX, ctx.measure));
  const events = model.periods.map((p) => p.events.map((e) => setText(e, labelFace, inner - 2 * padX, ctx.measure)));
  const periodH = Math.max(...periods.map((t) => t.height)) + fs * 0.7;
  const evGap = fs * 0.45;
  const evPad = fs * 0.3;
  const eventsH = Math.max(0, ...events.map((list) => list.reduce((a, t) => a + t.height + 2 * evPad + evGap, 0)));
  const titleText = model.title ?? title;
  const titleH = titleText ? setText(titleText, { ...labelFace, size: st.font.titleSize }, W, ctx.measure).height + fs * 0.6 : 0;
  const sectionTexts = model.sections.map((s) => setText(s, sectionFace, W, ctx.measure));
  const sectionH = model.sections.length ? Math.max(...sectionTexts.map((t) => t.height)) + fs * 0.6 : 0;
  const lineGap = fs * 1.2;
  const H = titleH + sectionH + periodH + lineGap * 2 + eventsH + fs * 0.6;
  const dr = new Drawing(st.font.family);
  paintGround(dr, st, W, H);
  let y = head(ctx, dr, titleText, W, fs * 0.3);
  const xAt = (i: number) => fs * 0.2 + i * colW;
  if (model.sections.length) {
    // Each section spans the periods it holds.
    model.sections.forEach((_, s) => {
      const idx = model.periods.map((p, i) => (p.section === s ? i : -1)).filter((i) => i >= 0);
      if (!idx.length) return;
      const a = xAt(idx[0]!) + fs * 0.15;
      const b = xAt(idx[idx.length - 1]! + 1) - fs * 0.15;
      const color = colorAt(ctx, s);
      dr.path(rectPath(a, y, b - a, sectionH - fs * 0.25, st.node.radius), { fill: tintHex(color, 0.16) });
      drawLines(dr, sectionTexts[s]!, (a + b) / 2, y + fs * 0.15, 'middle', st.text, sectionFace);
    });
    y += sectionH;
  }
  // The periods, then the line through their feet, then the events.
  const lineY = y + periodH + lineGap;
  dr.path(`M${f(xAt(0))} ${f(lineY)}H${f(xAt(model.periods.length))}`, { stroke: st.edge.color, width: st.edge.width * 1.6, cap: 'round' });
  model.periods.forEach((_, i) => {
    const color = tone(ctx, model, i);
    const x = xAt(i) + fs * 0.3;
    const t = periods[i]!;
    dr.path(rectPath(x, y + periodH - t.height - fs * 0.7, inner, t.height + fs * 0.7, st.node.radius + 1), { fill: color });
    drawLines(dr, t, x + inner / 2, y + periodH - t.height - fs * 0.35, 'middle', onColor(color), face);
    const cx = x + inner / 2;
    dr.path(`M${f(cx)} ${f(y + periodH)}V${f(lineY)}`, { stroke: color, width: st.edge.width });
    dr.path(ellipsePath(cx, lineY, fs * 0.28, fs * 0.28), { fill: color, stroke: st.edge.labelBackground ?? '#ffffff', width: st.edge.width });
    let ey = lineY + lineGap;
    if (events[i]!.length) dr.path(`M${f(cx)} ${f(lineY + fs * 0.28)}V${f(ey)}`, { stroke: tintHex(color, 0.6), width: st.edge.width, dash: [st.edge.width * 2, st.edge.width * 2] });
    for (const e of events[i]!) {
      const h = e.height + 2 * evPad;
      dr.path(rectPath(x, ey, inner, h, st.node.radius), { fill: tintHex(color, 0.12), stroke: tintHex(color, 0.5), width: st.node.strokeWidth });
      drawLines(dr, e, cx, ey + evPad, 'middle', st.text, labelFace);
      ey += h + evGap;
    }
  });
  return { drawing: dr, width: W, height: H };
}

function down(model: TimelineModel, ctx: ChartContext, title?: string): Out {
  const st = ctx.style;
  const fs = st.font.size;
  const W = ctx.width;
  const face: TextFace = { family: st.font.family, size: st.font.size, weight: st.font.titleWeight };
  const labelFace: TextFace = { family: st.font.family, size: st.font.labelSize, weight: st.font.weight };
  const sectionFace: TextFace = { ...labelFace, weight: st.font.titleWeight };
  const leftW = Math.min(W * 0.32, Math.max(fs * 4, ...model.periods.map((p) => ctx.measure(p.label, face))));
  const spineX = leftW + fs * 1.1;
  const rightX = spineX + fs * 1.1;
  const rightW = Math.max(fs * 6, W - rightX - fs * 0.3);
  const periods = model.periods.map((p) => setText(p.label, face, leftW, ctx.measure));
  const events = model.periods.map((p) => p.events.map((e) => setText(e, labelFace, rightW - fs * 0.6, ctx.measure)));
  const sections = model.sections.map((s) => setText(s, sectionFace, W - fs, ctx.measure));
  const gap = fs * 0.35;
  const rowH = (i: number) => Math.max(periods[i]!.height + fs * 0.3, events[i]!.reduce((a, t) => a + t.height + fs * 0.4 + gap, 0));
  const titleText = model.title ?? title;
  const titleH = titleText ? setText(titleText, { ...labelFace, size: st.font.titleSize }, W, ctx.measure).height + fs * 0.6 : 0;
  let bodyH = 0;
  let last: number | undefined = -1;
  model.periods.forEach((p, i) => {
    if (model.sections.length && p.section !== last) { last = p.section; if (p.section !== undefined) bodyH += sections[p.section]!.height + fs * 0.8; }
    bodyH += rowH(i) + fs * 0.6;
  });
  const H = titleH + bodyH + fs * 0.6;
  const dr = new Drawing(st.font.family);
  paintGround(dr, st, W, H);
  let y = head(ctx, dr, titleText, W, fs * 0.3);
  const y0 = y;
  dr.path(`M${f(spineX)} ${f(y0)}V${f(H - fs * 0.4)}`, { stroke: st.edge.color, width: st.edge.width * 1.6, cap: 'round' });
  last = -1;
  model.periods.forEach((p, i) => {
    if (model.sections.length && p.section !== last) {
      last = p.section;
      if (p.section !== undefined) {
        const t = sections[p.section]!;
        const color = colorAt(ctx, p.section);
        dr.path(rectPath(0, y, W, t.height + fs * 0.5, st.node.radius), { fill: tintHex(color, 0.16) });
        drawLines(dr, t, fs * 0.4, y + fs * 0.25, 'start', st.text, sectionFace);
        y += t.height + fs * 0.8;
      }
    }
    const color = tone(ctx, model, i);
    const t = periods[i]!;
    drawLines(dr, t, leftW, y, 'end', color, face);
    dr.path(ellipsePath(spineX, y + t.ascent - fs * 0.3, fs * 0.28, fs * 0.28), { fill: color, stroke: st.edge.labelBackground ?? '#ffffff', width: st.edge.width });
    let ey = y - fs * 0.15;
    for (const e of events[i]!) {
      const h = e.height + fs * 0.4;
      dr.path(rectPath(rightX, ey, Math.min(rightW, e.width + fs * 0.6), h, st.node.radius), { fill: tintHex(color, 0.12), stroke: tintHex(color, 0.5), width: st.node.strokeWidth });
      drawLines(dr, e, rightX + fs * 0.3, ey + fs * 0.2, 'start', st.text, labelFace);
      ey += h + gap;
    }
    y += rowH(i) + fs * 0.6;
  });
  return { drawing: dr, width: W, height: H };
}

