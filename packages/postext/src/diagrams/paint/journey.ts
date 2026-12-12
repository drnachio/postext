// User journeys (#1969): the tasks down the left under their sections, a
// face on a scale of 1 to 5 for each (frowning to smiling, its colour from
// the theme's critical red through grey to the palette's green) joined
// into the journey's profile, and a dot for each actor taking part. The
// actors are named in a key above.
import type { JourneyModel } from '../model.js';
import { setText, type SetText, type TextFace } from '../text.js';
import { Drawing, ellipsePath, f, rectPath } from './drawing.js';
import { drawLines, paintGround, warnOnce } from './graph.js';
import { colorAt, head, type ChartContext } from './charts.js';
import { tintHex } from '../style.js';

type Out = { drawing: Drawing; width: number; height: number };

interface Row {
  kind: 'section' | 'task';
  text: SetText;
  h: number;
  index?: number;
  section?: number;
}

/** A colour between `a` and `b` (hex), `t` of the way. */
function mix(a: string, b: string, t: number): string {
  const p = (h: string) => { const n = parseInt(h.replace('#', ''), 16); return [(n >> 16) & 255, (n >> 8) & 255, n & 255]; };
  if (!/^#[0-9a-f]{6}$/i.test(a) || !/^#[0-9a-f]{6}$/i.test(b)) return a;
  const x = p(a);
  const y = p(b);
  return `#${x.map((v, k) => Math.round(v + (y[k]! - v) * t).toString(16).padStart(2, '0')).join('')}`;
}

export function paintJourney(model: JourneyModel, ctx: ChartContext, title?: string): Out {
  const st = ctx.style;
  const fs = st.font.size;
  const W = ctx.width;
  const labelFace: TextFace = { family: st.font.family, size: st.font.labelSize, weight: st.font.weight };
  const sectionFace: TextFace = { ...labelFace, weight: st.font.titleWeight };
  if (model.tasks.length === 0) warnOnce(ctx, { kind: 'chartDataMissing' });
  const dot = fs * 0.32;
  const actorsW = model.actors.length ? model.actors.length * dot * 2.6 + fs * 0.6 : 0;
  const indent = model.sections.length ? fs * 0.7 : 0;
  const widest = Math.max(fs * 3, ...model.tasks.map((t) => ctx.measure(t.label, labelFace) + indent), ...model.sections.map((s) => ctx.measure(s, sectionFace)));
  const colW = Math.min(widest, W * 0.42);
  const x0 = colW + fs * 1.2;
  const trackW = Math.max(fs * 6, Math.min(fs * 14, W - x0 - actorsW - fs * 0.8));
  const xOf = (score: number) => x0 + ((score - 1) / 4) * trackW;
  const ax0 = x0 + trackW + fs * 1.1;
  const rows: Row[] = [];
  let section: number | undefined = -1;
  model.tasks.forEach((task, i) => {
    if (task.section !== section) {
      section = task.section;
      if (section !== undefined && model.sections[section]) {
        const t = setText(model.sections[section]!, sectionFace, colW, ctx.measure);
        rows.push({ kind: 'section', text: t, h: t.height + fs * 0.6, section });
      }
    }
    const t = setText(task.label, labelFace, colW - (task.section !== undefined ? indent : 0), ctx.measure);
    rows.push({ kind: 'task', text: t, h: Math.max(fs * 1.7, t.height + fs * 0.5), index: i, ...(task.section !== undefined ? { section: task.section } : {}) });
  });
  // The key of actors: dot and name, as many to a line as fit.
  const keyItems = model.actors.map((a) => ({ a, w: dot * 2 + fs * 0.35 + ctx.measure(a, labelFace) + fs * 0.9 }));
  const keyLines: Array<typeof keyItems> = [];
  let lineW = 0;
  for (const it of keyItems) {
    if (!keyLines.length || lineW + it.w > W) { keyLines.push([]); lineW = 0; }
    keyLines[keyLines.length - 1]!.push(it);
    lineW += it.w;
  }
  const keyH = keyLines.length * labelFace.size * 1.5 + (keyLines.length ? fs * 0.3 : 0);
  const titleText = model.title ?? title;
  const titleH = titleText ? setText(titleText, { ...labelFace, size: st.font.titleSize }, W, ctx.measure).height + fs * 0.6 : 0;
  const scaleH = labelFace.size * 1.6;
  const bodyH = rows.reduce((a, r) => a + r.h, 0);
  const H = titleH + keyH + scaleH + bodyH + fs * 0.6;
  const dr = new Drawing(st.font.family);
  paintGround(dr, st, W, H);
  let y = head(ctx, dr, titleText, W, fs * 0.3);
  const actorColor = (a: string) => colorAt(ctx, model.actors.indexOf(a) + 1);
  for (const line of keyLines) {
    let x = 0;
    for (const it of line) {
      dr.path(ellipsePath(x + dot, y + labelFace.size * 0.6, dot, dot), { fill: actorColor(it.a) });
      dr.text(x + dot * 2 + fs * 0.35, y + labelFace.size * 0.95, it.a, { size: labelFace.size, color: st.text, family: st.font.family });
      x += it.w;
    }
    y += labelFace.size * 1.5;
  }
  if (keyLines.length) y += fs * 0.3;
  // The scale: 1 to 5 over the track, a light rule at each step.
  const grid = tintHex(st.text.startsWith('#') ? st.text : '#000000', 0.15);
  const y0 = y + scaleH;
  const y1 = y0 + bodyH;
  for (let s = 1; s <= 5; s++) {
    dr.text(xOf(s), y + labelFace.size, new Intl.NumberFormat(ctx.lang || 'en').format(s), { size: labelFace.size, color: st.text, anchor: 'middle', family: st.font.family });
    dr.path(`M${f(xOf(s))} ${f(y0 - labelFace.size * 0.2)}V${f(y1)}`, { stroke: grid, width: Math.max(0.35, st.edge.width * 0.6) });
  }
  const low = st.classes.critical?.node?.stroke ?? '#b3261e';
  const high = colorAt(ctx, 2);
  const mid = tintHex(st.text.startsWith('#') ? st.text : '#000000', 0.45);
  const scoreColor = (s: number) => (s <= 3 ? mix(low, mid, (s - 1) / 2) : mix(mid, high, (s - 3) / 2));
  // Rows: section bands and names, task names; then the profile, faces
  // and actor dots over them.
  y = y0;
  const centres: Array<{ x: number; y: number; score: number; actors: string[] }> = [];
  for (const r of rows) {
    if (r.kind === 'section') {
      dr.path(rectPath(0, y + fs * 0.1, W, r.h - fs * 0.2, st.node.radius), { fill: tintHex(colorAt(ctx, r.section ?? 0), 0.12) });
      drawLines(dr, r.text, fs * 0.2, y + fs * 0.3, 'start', st.text, sectionFace);
    } else {
      const task = model.tasks[r.index!]!;
      drawLines(dr, r.text, task.section !== undefined ? indent : 0, y + (r.h - r.text.height) / 2, 'start', st.text, labelFace);
      centres.push({ x: xOf(task.score), y: y + r.h / 2, score: task.score, actors: task.actors });
    }
    y += r.h;
  }
  if (centres.length > 1) dr.path(centres.map((c, i) => `${i ? 'L' : 'M'}${f(c.x)} ${f(c.y)}`).join(''), { stroke: tintHex(colorAt(ctx, 0), 0.55), width: st.edge.width * 1.6, join: 'round', cap: 'round' });
  const fr = Math.min(fs * 0.55, (rows.find((r) => r.kind === 'task')?.h ?? fs * 1.7) * 0.34);
  for (const c of centres) {
    const col = scoreColor(c.score);
    dr.path(ellipsePath(c.x, c.y, fr, fr), { fill: tintHex(col, 0.3), stroke: col, width: st.edge.width * 1.2 });
    const eye = fr * 0.32;
    dr.path(ellipsePath(c.x - eye, c.y - fr * 0.22, fr * 0.09, fr * 0.11), { fill: col });
    dr.path(ellipsePath(c.x + eye, c.y - fr * 0.22, fr * 0.09, fr * 0.11), { fill: col });
    // The mouth bends with the score: down at 1, flat at 3, up at 5.
    const bend = ((c.score - 3) / 2) * fr * 0.32;
    const my = c.y + fr * 0.32 - bend / 2;
    dr.path(`M${f(c.x - fr * 0.42)} ${f(my)}Q${f(c.x)} ${f(my + bend * 1.6)} ${f(c.x + fr * 0.42)} ${f(my)}`, { stroke: col, width: st.edge.width * 1.1, cap: 'round' });
    c.actors.forEach((a, k) => dr.path(ellipsePath(ax0 + dot + k * dot * 2.6, c.y, dot, dot), { fill: actorColor(a) }));
  }
  return { drawing: dr, width: W, height: H };
}
