// Gantt charts (#1969): task names down the left as a table's first
// column, grouped under their sections, and their bars against a dated
// axis across the top, at the column's width. Days left out of the work
// are shaded; done tasks are pale, active ones outlined, critical ones
// ruled in the theme's `critical` colour; milestones are diamonds.
import type { GanttModel } from '../model.js';
import { setText, type SetText, type TextFace } from '../text.js';
import { Drawing, f, polygonPath, rectPath } from './drawing.js';
import { drawLines, paintGround, warnOnce } from './graph.js';
import { colorAt, head, type ChartContext } from './charts.js';
import { tintHex } from '../style.js';
import { DAY_MS, pickStep, readTickInterval, strftime, tickLabel, ticksOf, type TickStep } from './dates.js';
import { isExcluded } from '../mermaid/ganttDates.js';

type Out = { drawing: Drawing; width: number; height: number };

interface Row {
  kind: 'section' | 'task';
  text: SetText;
  h: number;
  task?: GanttModel['tasks'][number];
  section?: number;
}

export function paintGantt(model: GanttModel, ctx: ChartContext, title?: string): Out {
  const st = ctx.style;
  const fs = st.font.size;
  const labelFace: TextFace = { family: st.font.family, size: st.font.labelSize, weight: st.font.weight };
  const sectionFace: TextFace = { ...labelFace, weight: st.font.titleWeight };
  const W = ctx.width;
  if (model.tasks.length === 0) warnOnce(ctx, { kind: 'chartDataMissing' });
  const indent = model.sections.length ? fs * 0.7 : 0;
  const widest = Math.max(fs * 3, ...model.tasks.map((t) => ctx.measure(t.label, labelFace) + indent), ...model.sections.map((s) => ctx.measure(s, sectionFace)));
  const colW = Math.min(widest, W * 0.38);
  const rows: Row[] = [];
  let section: number | undefined = -1;
  const rowPad = fs * 0.45;
  for (const task of model.tasks) {
    if (task.section !== section) {
      section = task.section;
      if (section !== undefined && model.sections[section]) {
        const t = setText(model.sections[section]!, sectionFace, colW, ctx.measure);
        rows.push({ kind: 'section', text: t, h: t.height + rowPad * 1.6, section });
      }
    }
    const t = setText(task.label, labelFace, colW - (task.section !== undefined ? indent : 0), ctx.measure);
    rows.push({ kind: 'task', text: t, h: Math.max(fs * 1.45, t.height + rowPad), task, ...(task.section !== undefined ? { section: task.section } : {}) });
  }

  const lo0 = Math.min(...model.tasks.map((t) => t.start));
  const hi0 = Math.max(...model.tasks.map((t) => t.end));
  const lo = Number.isFinite(lo0) ? lo0 : 0;
  const hi = Number.isFinite(hi0) && hi0 > lo ? hi0 : lo + DAY_MS;
  const label = (t: number, s: TickStep, i: number) => (model.axisFormat ? strftime(t, model.axisFormat, ctx.lang) : tickLabel(t, s, ctx.lang, i === 0));
  const sampleW = (s: TickStep) => Math.max(...ticksOf(lo, hi, s).slice(0, 24).map((t, i) => ctx.measure(label(t, s, i), labelFace)), fs);
  const gap = fs * 0.9;
  const x0 = colW + fs * 0.9;
  // Room for half the last label past the end of the plot.
  const guess = sampleW({ unit: 'month', n: 1 });
  const x1 = Math.max(x0 + fs * 6, W - Math.min(guess / 2, fs * 2) - fs * 0.3);
  const plotW = x1 - x0;
  const step = readTickInterval(model.tickInterval) ?? pickStep(lo, hi, plotW, sampleW, gap, model.hasTime);
  const ticks = ticksOf(lo, hi, step);
  const xOf = (t: number) => x0 + ((t - lo) / (hi - lo)) * plotW;

  const dr = new Drawing(st.font.family);
  const titleText = model.title ?? title;
  const titleH = titleText ? setText(titleText, { ...labelFace, size: st.font.titleSize }, W, ctx.measure).height + fs * 0.6 : 0;
  const axisH = labelFace.size * 1.9;
  const bodyH = rows.reduce((a, r) => a + r.h, 0);
  const H = titleH + axisH + bodyH + fs * 0.8;
  paintGround(dr, st, W, H);
  const top = head(ctx, dr, titleText, W, fs * 0.3);
  const y0 = top + axisH;
  const y1 = y0 + bodyH;
  const grid = tintHex(st.text.startsWith('#') ? st.text : '#000000', 0.16);
  const shade = tintHex(st.text.startsWith('#') ? st.text : '#000000', 0.06);

  // Section bands behind their rows.
  let y = y0;
  let bandStart = y0;
  let bandSection: number | undefined;
  const closeBand = (end: number) => {
    if (bandSection !== undefined && bandSection % 2 === 1) dr.path(rectPath(0, bandStart, W, end - bandStart, 0), { fill: tintHex(colorAt(ctx, bandSection), 0.06), opacity: 0.9 });
  };
  for (const r of rows) {
    if (r.kind === 'section') { closeBand(y); bandStart = y; bandSection = r.section; }
    y += r.h;
  }
  closeBand(y);
  // Days left out of the work, shaded down the plot.
  const dayW = (DAY_MS / (hi - lo)) * plotW;
  if ((model.excludes.weekdays.length || model.excludes.dates.length) && dayW >= 1.5) {
    let d = '';
    for (let t = Math.floor(lo / DAY_MS) * DAY_MS; t < hi; t += DAY_MS) {
      if (!isExcluded(t, model.excludes)) continue;
      const a = Math.max(x0, xOf(t));
      const b = Math.min(x1, xOf(t + DAY_MS));
      if (b > a) d += rectPath(a, y0, b - a, bodyH, 0);
    }
    if (d) dr.path(d, { fill: shade });
  }
  // The axis: grid lines and dated labels.
  ticks.forEach((t, i) => {
    const x = xOf(t);
    dr.path(`M${f(x)} ${f(y0 - labelFace.size * 0.3)}V${f(y1)}`, { stroke: grid, width: Math.max(0.35, st.edge.width * 0.6) });
    const text = label(t, step, i);
    const w = ctx.measure(text, labelFace);
    const cx = Math.min(W - w / 2, Math.max(x0 + w / 2 - fs * 0.2, x));
    dr.text(cx, y0 - labelFace.size * 0.65, text, { size: labelFace.size, color: st.text, anchor: 'middle', family: st.font.family });
  });
  dr.path(`M${f(x0)} ${f(y0)}H${f(x1)}`, { stroke: st.edge.color, width: st.edge.width });
  const crit = st.classes.critical?.node?.stroke ?? '#b3261e';
  y = y0;
  for (const r of rows) {
    if (r.kind === 'section') {
      drawLines(dr, r.text, 0, y + rowPad * 0.9, 'start', st.text, sectionFace);
      y += r.h;
      continue;
    }
    const task = r.task!;
    drawLines(dr, r.text, task.section !== undefined ? indent : 0, y + (r.h - r.text.height) / 2, 'start', st.text, labelFace);
    const color = colorAt(ctx, task.section ?? 0);
    const cy = y + r.h / 2;
    const bh = Math.min(r.h * 0.6, fs * 1.05);
    if (task.milestone) {
      const s = bh * 0.62;
      const x = xOf(task.start);
      dr.path(polygonPath([{ x, y: cy - s }, { x: x + s, y: cy }, { x, y: cy + s }, { x: x - s, y: cy }]), { fill: task.done ? tintHex(color, 0.4) : color, stroke: task.crit ? crit : null, width: st.edge.width * 1.6, join: 'round' });
    } else {
      const a = xOf(task.start);
      const w = Math.max(1.5, xOf(task.end) - a);
      const fill = task.done ? tintHex(color, 0.28) : task.active ? tintHex(color, 0.45) : tintHex(color, 0.78);
      const stroke = task.crit ? crit : task.active ? color : task.done ? tintHex(color, 0.55) : null;
      dr.path(rectPath(a, cy - bh / 2, w, bh, Math.min(bh * 0.2, st.node.radius + 1)), { fill, stroke, width: task.crit ? st.edge.width * 2 : st.edge.width * 1.2 });
    }
    y += r.h;
  }
  return { drawing: dr, width: W, height: H };
}
