// Sequence diagrams (#1958): participants in columns spaced so every
// message's words fit, one row per message or note, fragments boxed round
// the columns they touch, activations as bars on the lifelines.
import type { SequenceModel } from '../model.js';
import { setText, type SetText, type TextFace } from '../text.js';
import { Drawing, ellipsePath, rectPath, polygonPath } from './drawing.js';
import { drawEnd } from './edges.js';
import { drawLines, paintGround, type PaintContext } from './graph.js';

interface Column {
  id: string;
  label: SetText;
  actor: boolean;
  w: number;
  h: number;
  x: number;
}

interface Frame {
  kind: string;
  text: SetText | undefined;
  top: number;
  bottom: number;
  dividers: Array<{ y: number; text: SetText | undefined }>;
  minX: number;
  maxX: number;
  depth: number;
  color?: string;
}

export function paintSequence(model: SequenceModel, ctx: PaintContext, title?: string): { drawing: Drawing; width: number; height: number; steps: number } {
  const st = ctx.style;
  const face: TextFace = { family: st.font.family, size: st.font.size, weight: st.font.titleWeight };
  const labelFace: TextFace = { family: st.font.family, size: st.font.labelSize, weight: st.font.weight };
  const fs = st.font.size;
  const padX = st.node.padX;
  const padY = st.node.padY;
  const gapX = st.spacing.node;
  const rowGap = fs * 0.9;

  // Columns, sized by their names.
  const cols: Column[] = model.participants.map((p) => {
    const label = setText(p.label, face, st.node.maxWidth, ctx.measure);
    const w = Math.max(label.width + 2 * padX, fs * 4);
    const h = p.actor ? fs * 2.4 + label.height + padY : label.height + 2 * padY;
    return { id: p.id, label, actor: p.actor, w, h, x: 0 };
  });
  const index = new Map(cols.map((c, i) => [c.id, i]));
  // Gaps between neighbours: what their boxes and the words of the
  // messages and notes between them need.
  const need = cols.map((c, i) => (i + 1 < cols.length ? (c.w + cols[i + 1]!.w) / 2 + gapX : 0));
  const want = (a: number, b: number, width: number) => {
    if (a === b) {
      if (a + 1 < cols.length) need[a] = Math.max(need[a]!, width);
      return;
    }
    const lo = Math.min(a, b);
    const hi = Math.max(a, b);
    let have = 0;
    for (let k = lo; k < hi; k++) have += need[k]!;
    if (have < width) need[hi - 1] = need[hi - 1]! + (width - have);
  };
  const texts = new Map<number, SetText>();
  model.events.forEach((ev, k) => {
    if (ev.type === 'message') {
      const t = setText(ev.text, labelFace, st.node.maxWidth * 1.6, ctx.measure);
      texts.set(k, t);
      const a = index.get(ev.from)!;
      const b = index.get(ev.to)!;
      want(a, b, t.width + fs * (a === b ? 3 : 1.6) + (ev.number !== undefined ? fs * 1.4 : 0));
    } else if (ev.type === 'note') {
      const t = setText(ev.text, labelFace, st.node.maxWidth, ctx.measure);
      texts.set(k, t);
      const ids = ev.over.map((id) => index.get(id)!);
      const lo = Math.min(...ids);
      const hi = Math.max(...ids);
      const w = t.width + 2 * padX * 0.8;
      if (ev.side === 'right') want(lo, lo, w + fs);
      else if (ev.side === 'left' && lo > 0) want(lo - 1, lo - 1, w + fs);
      else if (hi > lo) want(lo, hi, w - (cols[lo]!.w + cols[hi]!.w) / 4);
    } else if ((ev.type === 'open' || ev.type === 'else') && ev.text) {
      texts.set(k, setText(ev.text, labelFace, st.node.maxWidth * 1.6, ctx.measure));
    }
  });
  let x = cols[0] ? cols[0].w / 2 + fs : 0;
  // A note left of the first column needs room before it.
  const leftNote = model.events.reduce((m, ev, k) => (ev.type === 'note' && ev.side === 'left' && index.get(ev.over[0]!) === 0 ? Math.max(m, texts.get(k)!.width + 2 * padX + fs) : m), 0);
  x += leftNote;
  cols.forEach((c, i) => { c.x = x; x += need[i]!; });
  const rightmost = cols.length ? cols[cols.length - 1]!.x + cols[cols.length - 1]!.w / 2 : 0;
  const rightNote = model.events.reduce((m, ev, k) => (ev.type === 'note' && ev.side === 'right' && index.get(ev.over[0]!) === cols.length - 1 ? Math.max(m, texts.get(k)!.width + 2 * padX + fs) : m), 0);
  const selfLast = model.events.reduce((m, ev, k) => (ev.type === 'message' && ev.from === ev.to && index.get(ev.from) === cols.length - 1 ? Math.max(m, texts.get(k)!.width + fs * 3) : m), 0);

  const titleSet = title ? setText(title, { ...face, size: st.font.titleSize }, Math.max(x, st.node.maxWidth * 2), ctx.measure) : undefined;
  const margin = fs * 0.4 + (st.background ? fs * 0.6 : 0);
  const boxHead = model.boxes.length ? labelFace.size * 1.6 : 0;
  const top = margin + (titleSet ? titleSet.height + fs * 0.6 : 0) + boxHead;
  const headH = Math.max(0, ...cols.map((c) => c.h));
  let y = top + headH + rowGap;

  // Rows.
  const frames: Frame[] = [];
  const open: Frame[] = [];
  const active = new Map<string, number[]>();
  const bars: Array<{ col: number; y0: number; y1: number; depth: number }> = [];
  type Row = { k: number; y: number };
  const rows: Row[] = [];
  const touch = (lo: number, hi: number) => {
    for (const f of open) { f.minX = Math.min(f.minX, lo); f.maxX = Math.max(f.maxX, hi); }
  };
  const activate = (id: string, at: number) => (active.get(id) ?? active.set(id, []).get(id)!).push(at);
  const deactivate = (id: string, at: number) => {
    const stack = active.get(id);
    const y0 = stack?.pop();
    if (y0 !== undefined) bars.push({ col: index.get(id)!, y0, y1: at, depth: stack!.length });
  };
  model.events.forEach((ev, k) => {
    switch (ev.type) {
      case 'message': {
        const t = texts.get(k)!;
        const a = cols[index.get(ev.from)!]!;
        const b = cols[index.get(ev.to)!]!;
        y += t.height;
        rows.push({ k, y });
        touch(Math.min(a.x, b.x), Math.max(a.x, b.x) + (ev.from === ev.to ? t.width + fs * 2 : 0));
        if (ev.from === ev.to) y += fs * 1.4;
        if (ev.activate) activate(ev.to, y);
        if (ev.deactivate) deactivate(ev.from, y);
        y += rowGap;
        break;
      }
      case 'note': {
        const t = texts.get(k)!;
        rows.push({ k, y });
        const ids = ev.over.map((id) => cols[index.get(id)!]!);
        touch(Math.min(...ids.map((c) => c.x)) - (ev.side === 'left' ? t.width + 2 * padX : 0), Math.max(...ids.map((c) => c.x)) + (ev.side === 'right' ? t.width + 2 * padX : 0));
        y += t.height + 2 * padY * 0.8 + rowGap;
        break;
      }
      case 'activate': activate(ev.id, y - rowGap / 2); break;
      case 'deactivate': deactivate(ev.id, y - rowGap / 2); break;
      case 'open': {
        const t = texts.get(k);
        const f: Frame = { kind: ev.kind, text: t, top: y, bottom: y, dividers: [], minX: Infinity, maxX: -Infinity, depth: open.length, ...(ev.color ? { color: ev.color } : {}) };
        frames.push(f);
        open.push(f);
        y += ev.kind === 'rect' ? rowGap / 2 : Math.max(labelFace.size * 1.6, (t?.height ?? 0) + labelFace.size * 0.4) + rowGap / 2;
        break;
      }
      case 'else': {
        const f = open[open.length - 1];
        if (f) f.dividers.push({ y, text: texts.get(k) });
        y += (texts.get(k)?.height ?? labelFace.size) + rowGap * 0.6;
        break;
      }
      case 'close': {
        const f = open.pop();
        if (f) f.bottom = y;
        y += rowGap * 0.6;
        break;
      }
    }
  });
  for (const f of open) f.bottom = y;
  for (const [id, stack] of active) while (stack.length) deactivate(id, y);
  const lifeEnd = y + rowGap * 0.5;
  const H = lifeEnd + headH + margin;
  const W = Math.max(rightmost + Math.max(rightNote, selfLast, fs) + margin, titleSet ? titleSet.width + 2 * margin : 0, ...frames.map((f) => f.maxX + fs * 1.5 + margin));

  const dr = new Drawing(st.font.family);
  paintGround(dr, st, W, H);
  if (titleSet) drawLines(dr, titleSet, W / 2, margin, 'middle', st.text, { ...face, size: st.font.titleSize });

  // Participant boxes (`box … end`).
  model.boxes.forEach((bx, i) => {
    const members = cols.filter((c) => model.participants.find((p) => p.id === c.id)?.box === i);
    if (!members.length) return;
    const x0 = Math.min(...members.map((c) => c.x - c.w / 2)) - fs * 0.5;
    const x1 = Math.max(...members.map((c) => c.x + c.w / 2)) + fs * 0.5;
    dr.path(rectPath(x0, top - boxHead, x1 - x0, H - margin - (top - boxHead), st.group.radius), { fill: st.group.fill, stroke: st.group.stroke, width: st.group.strokeWidth });
    if (bx.label) dr.text((x0 + x1) / 2, top - boxHead + labelFace.size * 1.15, bx.label, { size: labelFace.size, color: st.group.text, weight: st.font.titleWeight, anchor: 'middle', family: st.font.family });
  });

  // Fragments, the outermost first.
  for (const f of [...frames].sort((a, b) => a.depth - b.depth)) {
    const inset = fs * 0.9 - f.depth * fs * 0.25;
    const x0 = (Number.isFinite(f.minX) ? f.minX : cols[0]?.x ?? 0) - inset - fs * 0.6;
    const x1 = (Number.isFinite(f.maxX) ? f.maxX : cols[0]?.x ?? 0) + inset + fs * 0.6;
    const h = f.bottom - f.top;
    if (f.kind === 'rect') {
      dr.path(rectPath(x0, f.top, x1 - x0, h, 0), { fill: cssColor(f.color) ?? st.group.fill ?? st.note.fill, opacity: 0.5 });
      continue;
    }
    dr.path(rectPath(x0, f.top, x1 - x0, h, 0), { stroke: st.group.stroke, width: st.group.strokeWidth, ...(st.group.fill ? { fill: null } : {}) });
    const tag = f.kind;
    const tw = ctx.measure(tag, { ...labelFace, weight: st.font.titleWeight }) + fs * 0.9;
    const th = labelFace.size * 1.45;
    dr.path(polygonPath([{ x: x0, y: f.top }, { x: x0 + tw, y: f.top }, { x: x0 + tw, y: f.top + th * 0.7 }, { x: x0 + tw - fs * 0.35, y: f.top + th }, { x: x0, y: f.top + th }]), { fill: st.group.fill ?? st.note.fill, stroke: st.group.stroke, width: st.group.strokeWidth });
    dr.text(x0 + fs * 0.4, f.top + th * 0.72, tag, { size: labelFace.size, color: st.group.text, weight: st.font.titleWeight, family: st.font.family });
    if (f.text) drawLines(dr, bracket(f.text), x0 + tw + fs * 0.5, f.top + labelFace.size * 0.15, 'start', st.group.text, labelFace);
    for (const dv of f.dividers) {
      dr.path(`M${x0} ${dv.y}H${x1}`, { stroke: st.group.stroke, width: st.group.strokeWidth, dash: [st.group.strokeWidth * 4 + 1, st.group.strokeWidth * 3 + 1] });
      // Set where the fragment's own condition stands, clear of the lifelines in the middle.
      if (dv.text) drawLines(dr, bracket(dv.text), x0 + tw + fs * 0.5, dv.y + labelFace.size * 0.15, 'start', st.group.text, labelFace);
    }
  }

  // Lifelines and activations.
  for (const c of cols) {
    dr.path(`M${c.x} ${top + headH}V${lifeEnd}`, { stroke: st.group.stroke, width: st.edge.width * 0.8, dash: [fs * 0.3, fs * 0.25] });
  }
  const barW = fs * 0.6;
  for (const b of bars) {
    const c = cols[b.col]!;
    dr.path(rectPath(c.x - barW / 2 + b.depth * barW * 0.4, b.y0, barW, Math.max(fs * 0.6, b.y1 - b.y0), 0), { fill: st.note.fill ?? st.node.fill, stroke: st.node.stroke, width: st.node.strokeWidth });
  }
  const barShift = (col: number, at: number, toward: number) => {
    let depth = -1;
    for (const b of bars) if (b.col === col && b.y0 <= at && at <= b.y1) depth = Math.max(depth, b.depth);
    return depth < 0 ? 0 : (barW / 2 + depth * barW * 0.4) * Math.sign(toward || 1);
  };

  // Messages and notes, each a step of its own (#1971).
  let steps = 0;
  for (const row of rows) {
    const ev = model.events[row.k]!;
    if (ev.type === 'message' || ev.type === 'note') dr.beginStep(++steps);
    if (ev.type === 'message') {
      const t = texts.get(row.k)!;
      const ai = index.get(ev.from)!;
      const bi = index.get(ev.to)!;
      const a = cols[ai]!;
      const b = cols[bi]!;
      const dash = ev.line === 'dotted' ? [fs * 0.35, fs * 0.25] : null;
      const ends = { color: st.edge.color, width: st.edge.width, paper: st.edge.labelBackground ?? st.background ?? '#ffffff', size: st.edge.capSize, head: ev.head === 'async' ? 'line' as const : st.edge.arrowHead };
      const end = ev.head === 'arrow' || ev.head === 'async' ? 'arrow' : ev.head === 'cross' ? 'cross' : 'none';
      let labelX = (a.x + b.x) / 2;
      if (ai === bi) {
        const x0 = a.x + barShift(ai, row.y, 1);
        const w = fs * 1.8;
        const hgt = fs * 1.4;
        dr.path(`M${x0} ${row.y}H${x0 + w}V${row.y + hgt}H${x0 + (end !== 'none' ? st.edge.capSize * 0.85 : 0)}`, { stroke: st.edge.color, width: st.edge.width, dash });
        drawEnd(dr, end, { x: x0, y: row.y + hgt }, { x: -1, y: 0 }, ends);
        labelX = x0 + w + fs * 0.3;
        drawLines(dr, t, labelX, row.y - t.height + labelFace.size * 0.05, 'start', st.edge.text, labelFace);
      } else {
        const dir = Math.sign(b.x - a.x);
        const x0 = a.x + barShift(ai, row.y, dir);
        const x1 = b.x - barShift(bi, row.y, dir) * 1;
        const inset = end === 'arrow' && ends.head !== 'line' ? st.edge.capSize * 0.85 : 0;
        dr.path(`M${x0} ${row.y}H${x1 - dir * inset}`, { stroke: st.edge.color, width: st.edge.width, dash });
        drawEnd(dr, end, { x: x1, y: row.y }, { x: dir, y: 0 }, ends);
        drawLines(dr, t, labelX, row.y - t.height - labelFace.size * 0.2, 'middle', st.edge.text, labelFace);
      }
      if (ev.number !== undefined) {
        const r = fs * 0.55;
        const cx = a.x + (ai === bi ? 0 : Math.sign(b.x - a.x) * (barShift(ai, row.y, 1) + r * 0.2));
        dr.path(ellipsePath(cx, row.y, r, r), { fill: st.edge.color });
        dr.text(cx, row.y + fs * 0.27, String(ev.number), { size: fs * 0.7, color: st.edge.labelBackground ?? '#ffffff', weight: st.font.titleWeight, anchor: 'middle', family: st.font.family });
      }
    } else if (ev.type === 'note') {
      const t = texts.get(row.k)!;
      const ids = ev.over.map((id) => cols[index.get(id)!]!);
      const w = t.width + 2 * padX * 0.8;
      const h = t.height + 2 * padY * 0.8;
      let x0: number;
      if (ev.side === 'left') x0 = ids[0]!.x - fs * 0.6 - w;
      else if (ev.side === 'right') x0 = ids[0]!.x + fs * 0.6;
      else {
        const lo = Math.min(...ids.map((c) => c.x));
        const hi = Math.max(...ids.map((c) => c.x));
        const ww = Math.max(w, hi - lo + fs * 2);
        x0 = (lo + hi) / 2 - ww / 2;
        notePath(dr, x0, row.y, ww, h, st);
        drawLines(dr, t, x0 + ww / 2, row.y + padY * 0.8, 'middle', st.note.text, labelFace);
        continue;
      }
      notePath(dr, x0, row.y, w, h, st);
      drawLines(dr, t, x0 + w / 2, row.y + padY * 0.8, 'middle', st.note.text, labelFace);
    }
  }

  dr.endSteps();
  // Participants, at the head and the foot.
  for (const c of cols) {
    for (const yy of [top + headH - c.h, lifeEnd]) paintParticipant(dr, c, yy, st, face);
  }
  return { drawing: dr, width: W, height: H, steps };
}

function bracket(t: SetText): SetText {
  return { ...t, lines: t.lines.map((l, i) => (i === 0 ? `[${l}` : l)).map((l, i, all) => (i === all.length - 1 ? `${l}]` : l)) };
}

function notePath(dr: Drawing, x: number, y: number, w: number, h: number, st: PaintContext['style']): void {
  const c = Math.min(w, h) * 0.25;
  dr.path(polygonPath([{ x, y }, { x: x + w - c, y }, { x: x + w, y: y + c }, { x: x + w, y: y + h }, { x, y: y + h }]), { fill: st.note.fill, stroke: st.note.stroke, width: st.note.strokeWidth });
}

function paintParticipant(dr: Drawing, c: Column, top: number, st: PaintContext['style'], face: TextFace): void {
  if (c.actor) {
    const fs = st.font.size;
    const cx = c.x;
    const head = fs * 0.42;
    const y0 = top + head;
    const s = { stroke: st.node.stroke, width: st.node.strokeWidth * 1.2, cap: 'round' as const };
    dr.path(ellipsePath(cx, y0, head, head), { fill: st.node.fill, ...s });
    dr.path(`M${cx} ${y0 + head}V${y0 + head + fs * 0.9}M${cx - fs * 0.6} ${y0 + head + fs * 0.35}H${cx + fs * 0.6}M${cx - fs * 0.55} ${y0 + head + fs * 1.55}L${cx} ${y0 + head + fs * 0.9}L${cx + fs * 0.55} ${y0 + head + fs * 1.55}`, s);
    drawLines(dr, c.label, cx, top + fs * 2.4, 'middle', st.node.text, face);
    return;
  }
  dr.path(rectPath(c.x - c.w / 2, top, c.w, c.h, st.node.radius), { fill: st.node.fill, stroke: st.node.stroke, width: st.node.strokeWidth });
  drawLines(dr, c.label, c.x, top + (c.h - c.label.height) / 2, 'middle', st.node.text, face);
}

/** `rgb(…)` / `rgba(…)` / hex written in a `rect` fragment. */
function cssColor(s: string | undefined): string | undefined {
  if (!s) return undefined;
  const t = s.trim();
  if (/^#[0-9a-f]{3,8}$/i.test(t)) return t;
  const m = /^rgba?\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)/i.exec(t);
  if (m) return `#${[m[1], m[2], m[3]].map((v) => Number(v).toString(16).padStart(2, '0')).join('')}`;
  return undefined;
}
