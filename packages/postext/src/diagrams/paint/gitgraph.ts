// Git graphs (#1969): a lane per branch in its own colour, commits along
// it in the order they were made, a branch leaving its parent commit with
// a rounded turn and a merge joining from the other lane. Named commits
// print their id, tags hang beside them. Lanes run across (`LR`, the
// default) or down (`TB`, `BT`); words always stand level.
import type { GitCommit, GitGraphModel } from '../model.js';
import { setText, type TextFace } from '../text.js';
import { Drawing, ellipsePath, f, polygonPath, rectPath, type Pt } from './drawing.js';
import { paintGround, warnOnce } from './graph.js';
import { colorAt, head, onColor, type ChartContext } from './charts.js';
import { tintHex } from '../style.js';

type Out = { drawing: Drawing; width: number; height: number };

export function paintGitGraph(model: GitGraphModel, ctx: ChartContext, title?: string): Out {
  const st = ctx.style;
  const fs = st.font.size;
  const labelFace: TextFace = { family: st.font.family, size: st.font.labelSize, weight: st.font.weight };
  const nameFace: TextFace = { ...labelFace, weight: st.font.titleWeight };
  const tagFace: TextFace = { ...labelFace, size: labelFace.size * 0.92 };
  if (model.commits.length === 0) warnOnce(ctx, { kind: 'chartDataMissing' });
  const across = model.direction === 'LR';
  // Lanes: by `order`, else as the branches were made.
  const lanes = model.branches.map((b, i) => ({ ...b, i })).sort((a, b) => (a.order ?? a.i) - (b.order ?? b.i) || a.i - b.i);
  const laneOf = new Map(lanes.map((b, k) => [b.name, k]));
  const color = (branch: string) => colorAt(ctx, laneOf.get(branch) ?? 0);
  const idW = (c: GitCommit) => (c.named ? ctx.measure(c.id, labelFace) : 0);
  const tagW = (c: GitCommit) => c.tags.reduce((a, t) => a + ctx.measure(t, tagFace) + tagFace.size * 1.4, 0);
  const lineH = labelFace.size * 1.25;
  const anyNamed = model.commits.some((c) => c.named);
  const anyTags = model.commits.some((c) => c.tags.length);
  const dot = fs * 0.42;
  const nameW = Math.max(...lanes.map((b) => ctx.measure(b.name, nameFace))) + fs * 0.9;

  // Along the lanes: room for each commit's words beside its neighbour's.
  const along: number[] = [];
  let pos = 0;
  model.commits.forEach((c, i) => {
    if (i > 0) {
      const prev = model.commits[i - 1]!;
      const need = across ? (Math.max(idW(prev), tagW(prev)) + Math.max(idW(c), tagW(c))) / 2 + fs * 0.7 : lineH * 1.5;
      pos += Math.max(fs * 2.3, need);
    }
    along.push(pos);
  });
  const length = pos;
  const laneGap = across
    ? fs * 1.5 + (anyNamed ? lineH * 1.15 : 0) + (anyTags ? lineH * 1.35 : 0)
    : Math.max(fs * 2.4, nameW + fs * 0.4, ...model.commits.map((c) => idW(c) + (c.tags.length ? tagW(c) + fs * 0.4 : 0) + fs * 1.6));
  const titleFace: TextFace = { family: st.font.family, size: st.font.titleSize, weight: st.font.titleWeight };
  const margin = fs * 0.5;
  const edgeRoom = across ? Math.max(fs, ...model.commits.map((c) => Math.max(idW(c), tagW(c)) / 2)) : lineH;
  const W0 = across ? nameW + fs + length + edgeRoom + margin : margin + nameW / 2 + lanes.length * laneGap;
  const titleH = title ? setText(title, titleFace, W0, ctx.measure).height + fs * 0.6 : 0;
  const headH = across ? (anyTags ? lineH * 1.35 : 0) + dot + margin : lineH * 1.6 + margin;
  const H = across ? titleH + headH + (lanes.length - 1) * laneGap + dot + (anyNamed ? lineH * 1.2 : 0) + margin : titleH + headH + length + edgeRoom + margin;
  const W = W0;
  const dr = new Drawing(st.font.family);
  paintGround(dr, st, W, H);
  const top = head(ctx, dr, title, W, fs * 0.3) + headH;
  const reverse = model.direction === 'BT';
  const at = (lane: number, a: number): Pt => across
    ? { x: nameW + fs + a, y: top + lane * laneGap }
    : { x: margin + nameW / 2 + lane * laneGap, y: reverse ? top + length - a : top + a };
  const ptOf = (c: GitCommit, i: number) => at(laneOf.get(c.branch) ?? 0, along[i]!);
  const index = new Map(model.commits.map((c, i) => [c.id, i]));

  // Lane guides and branch names.
  lanes.forEach((b, k) => {
    const own = model.commits.map((c, i) => (c.branch === b.name ? i : -1)).filter((i) => i >= 0);
    const c0 = tintHex(colorAt(ctx, k), 0.35);
    const a = at(k, 0);
    const z = at(k, length);
    dr.path(`M${f(a.x)} ${f(a.y)}L${f(z.x)} ${f(z.y)}`, { stroke: c0, width: st.edge.width * 0.8, dash: [st.edge.width * 3, st.edge.width * 3] });
    const w = ctx.measure(b.name, nameFace) + fs * 0.6;
    const hh = lineH * 1.05;
    const lx = across ? fs * 0.1 : a.x - w / 2;
    const ly = across ? a.y - hh / 2 : (reverse ? z.y + lineH * 0.4 : top - headH + margin * 0.5);
    dr.path(rectPath(lx, ly, w, hh, hh / 2), { fill: own.length ? colorAt(ctx, k) : tintHex(colorAt(ctx, k), 0.4) });
    dr.text(lx + w / 2, ly + hh * 0.72, b.name, { size: nameFace.size, color: onColor(colorAt(ctx, k)), anchor: 'middle', weight: nameFace.weight, family: st.font.family });
  });

  // The lines between commits.
  const r = Math.min(laneGap / 2, fs * 0.9);
  const firstOn = new Set<string>();
  const seen = new Set<string>();
  for (const c of model.commits) if (!seen.has(c.branch)) { seen.add(c.branch); firstOn.add(c.id); }
  model.commits.forEach((c, i) => {
    const b = ptOf(c, i);
    c.parents.forEach((pid, k) => {
      const j = index.get(pid);
      if (j === undefined) return;
      const p = model.commits[j]!;
      const a = ptOf(p, j);
      const same = p.branch === c.branch;
      const branchOff = k === 0 && !same && firstOn.has(c.id);
      const stroke = same || branchOff ? color(c.branch) : color(p.branch);
      const width = st.edge.width * 2;
      if (same) { dr.path(`M${f(a.x)} ${f(a.y)}L${f(b.x)} ${f(b.y)}`, { stroke, width, cap: 'round' }); return; }
      dr.path(turn(a, b, r, across, branchOff, reverse), { stroke, width, cap: 'round', join: 'round' });
    });
  });

  // The commits, their ids and tags.
  const paper = st.edge.labelBackground ?? st.background ?? '#ffffff';
  model.commits.forEach((c, i) => {
    const p = ptOf(c, i);
    const col = color(c.branch);
    if (c.type === 'highlight') dr.path(rectPath(p.x - dot, p.y - dot, dot * 2, dot * 2, dot * 0.2), { fill: col, stroke: paper, width: st.edge.width });
    else dr.path(ellipsePath(p.x, p.y, dot, dot), { fill: col, stroke: paper, width: st.edge.width });
    if (c.type === 'merge') dr.path(ellipsePath(p.x, p.y, dot * 0.5, dot * 0.5), { fill: paper });
    if (c.type === 'cherryPick') dr.path(ellipsePath(p.x, p.y, dot * 0.32, dot * 0.32), { fill: paper });
    if (c.type === 'reverse') dr.path(`M${f(p.x - dot * 0.5)} ${f(p.y - dot * 0.5)}L${f(p.x + dot * 0.5)} ${f(p.y + dot * 0.5)}M${f(p.x + dot * 0.5)} ${f(p.y - dot * 0.5)}L${f(p.x - dot * 0.5)} ${f(p.y + dot * 0.5)}`, { stroke: paper, width: st.edge.width * 1.4, cap: 'round' });
    if (c.named) {
      if (across) dr.text(p.x, p.y + dot + lineH * 0.95, c.id, { size: labelFace.size, color: st.text, anchor: 'middle', family: st.font.family });
      else dr.text(p.x + dot + fs * 0.4, p.y + labelFace.size * 0.35, c.id, { size: labelFace.size, color: st.text, family: st.font.family });
    }
    let tx = across ? p.x - tagW(c) / 2 : p.x + dot + fs * 0.4 + idW(c) + (c.named ? fs * 0.4 : 0);
    for (const t of c.tags) {
      const w = ctx.measure(t, tagFace) + tagFace.size * 1.1;
      const hh = tagFace.size * 1.35;
      const ty = across ? p.y - dot - fs * 0.3 - hh : p.y - hh / 2;
      const nib = hh * 0.4;
      dr.path(polygonPath([{ x: tx + nib, y: ty }, { x: tx + w, y: ty }, { x: tx + w, y: ty + hh }, { x: tx + nib, y: ty + hh }, { x: tx, y: ty + hh / 2 }]), { fill: tintHex(col, 0.18), stroke: col, width: st.node.strokeWidth, join: 'round' });
      dr.text(tx + nib + (w - nib) / 2, ty + hh * 0.72, t, { size: tagFace.size, color: st.text, anchor: 'middle', family: st.font.family });
      tx += w + tagFace.size * 0.3;
    }
  });
  return { drawing: dr, width: W, height: H };
}

/** The line from commit `a` to `b` on another lane: a branch leaving
 *  `a` turns across first, then runs along; a merge runs along `a`'s lane
 *  and turns across into `b`. */
function turn(a: Pt, b: Pt, r: number, across: boolean, branchOff: boolean, reverse: boolean): string {
  if (across) {
    const sy = Math.sign(b.y - a.y) || 1;
    const sx = Math.sign(b.x - a.x) || 1;
    if (branchOff) return `M${f(a.x)} ${f(a.y)}V${f(b.y - sy * r)}Q${f(a.x)} ${f(b.y)} ${f(a.x + sx * r)} ${f(b.y)}H${f(b.x)}`;
    return `M${f(a.x)} ${f(a.y)}H${f(b.x - sx * r)}Q${f(b.x)} ${f(a.y)} ${f(b.x)} ${f(a.y + sy * r)}V${f(b.y)}`;
  }
  const sx = Math.sign(b.x - a.x) || 1;
  const sy = Math.sign(b.y - a.y) || (reverse ? -1 : 1);
  if (branchOff) return `M${f(a.x)} ${f(a.y)}H${f(b.x - sx * r)}Q${f(b.x)} ${f(a.y)} ${f(b.x)} ${f(a.y + sy * r)}V${f(b.y)}`;
  return `M${f(a.x)} ${f(a.y)}V${f(b.y - sy * r)}Q${f(a.x)} ${f(b.y)} ${f(a.x + sx * r)} ${f(b.y)}H${f(b.x)}`;
}
