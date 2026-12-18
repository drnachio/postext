// Graph diagrams (#1958): flowcharts, state, class and ER diagrams sized in
// the book's fonts, laid out by the layered layout, and drawn — groups
// first, then edges, then nodes and their words.
import type { GraphEdge, GraphModel, GraphNode, NodeShape, SourceClassDefs, SourceStyle } from '../model.js';
import type { DiagramPaintStyle, BoxPaint } from '../style.js';
import type { DiagramNodeBox, DiagramNudge, DiagramWarning } from '../types.js';
import type { LayoutEdgeIn, LayoutNodeIn } from '../layout/layered.js';
import { layeredCompound, type CompoundClusterIn } from '../layout/compound.js';
import { setText, type Measure, type SetText, type TextFace } from '../text.js';
import { Drawing, rectPath, sketchPath, type Pt } from './drawing.js';
import { shapeExtent, shapeOutline, shapeSize } from './shapes.js';
import { drawEnd, endInset, endReach, inset, roundedPolyline, splinePath } from './edges.js';
import { safeDiagramLink } from '../mermaid/common.js';

export interface PaintContext {
  style: DiagramPaintStyle;
  measure: Measure;
  classDefs: SourceClassDefs;
  warnings: DiagramWarning[];
  /** Layout hints (#1972): nodes moved by hand, in em of the node labels. */
  nudge?: Readonly<Record<string, DiagramNudge>>;
}

interface NodePaint extends BoxPaint {
  fontWeight: number;
}

/** A node's paint: the theme's, its classes', then what the source wrote
 *  when the book honours it. */
function nodePaint(n: GraphNode | undefined, base: BoxPaint, ctx: PaintContext, baseWeight: number, sourceStyle?: SourceStyle, classes: readonly string[] = n?.classes ?? []): NodePaint {
  const out: NodePaint = { ...base, fontWeight: baseWeight };
  for (const c of classes) {
    const k = ctx.style.classes[c];
    if (k?.node) Object.assign(out, k.node);
    else if (ctx.style.sourceStyles === 'honour' && ctx.classDefs[c]) applySource(out, ctx.classDefs[c]!);
    else if (ctx.classDefs[c] && ctx.style.sourceStyles === 'classes') warnOnce(ctx, { kind: 'diagramUnknownClass', name: c });
    else if (!ctx.classDefs[c] && !k) warnOnce(ctx, { kind: 'diagramUnknownClass', name: c });
  }
  const own = sourceStyle ?? n?.style;
  if (own) {
    if (ctx.style.sourceStyles === 'honour') applySource(out, own);
    else if (ctx.style.sourceStyles === 'classes') warnOnce(ctx, { kind: 'diagramStyleIgnored' });
  }
  return out;
}

function applySource(out: NodePaint, s: SourceStyle): void {
  if (s.fill) out.fill = s.fill === 'none' || s.fill === 'transparent' ? null : s.fill;
  if (s.stroke) out.stroke = s.stroke;
  if (s.strokeWidth !== undefined) out.strokeWidth = s.strokeWidth;
  if (s.color) out.text = s.color;
  if (s.dash) out.dash = true;
  if (s.fontWeight) out.fontWeight = /bold/.test(s.fontWeight) ? 700 : Number(s.fontWeight) || out.fontWeight;
}

export function warnOnce(ctx: PaintContext, w: DiagramWarning): void {
  if (!ctx.warnings.some((x) => x.kind === w.kind && x.name === w.name)) ctx.warnings.push(w);
}

interface Sized {
  node: GraphNode;
  w: number;
  h: number;
  text: SetText;
  /** Class/ER boxes: the title's words and each compartment's rows. */
  boxes?: { title: SetText; annotation?: SetText; rows: Array<Array<{ text: SetText; italic?: boolean; cells?: Array<{ text: string; w: number }> }>>; colWidths?: number[] };
  paint: NodePaint;
}

const dashOf = (on: boolean, width: number): number[] | null => (on ? [Math.max(2, width * 4), Math.max(2, width * 3)] : null);

/** Where things stand in a drawn graph, for the layout's fidelity
 *  measures (#1970): node boxes and edge lines in the drawing's own
 *  coordinates, centres and sizes. */
export interface GraphGeometry {
  nodes: Array<{ id: string; shape: NodeShape; x: number; y: number; w: number; h: number }>;
  /** `first`: the first point the edge passes after leaving its source
   *  (a rank between, or the target). */
  edges: Array<{ from: string; to: string; points: Pt[]; first: Pt; label?: { x: number; y: number; w: number; h: number } }>;
}

/** Lay out and draw a graph diagram. */
export function paintGraph(model: GraphModel, ctx: PaintContext, title?: string): { drawing: Drawing; width: number; height: number; geometry: GraphGeometry; nodes: DiagramNodeBox[] } {
  const st = ctx.style;
  const face: TextFace = { family: st.font.family, size: st.font.size, weight: st.font.weight };
  const titleFace: TextFace = { ...face, weight: st.font.titleWeight };
  const labelFace: TextFace = { family: st.font.family, size: st.font.labelSize, weight: st.font.weight };
  const groupFace: TextFace = { family: st.font.family, size: st.font.labelSize, weight: st.font.titleWeight };
  const sideways = model.direction === 'LR' || model.direction === 'RL';

  // Notes become nodes of their own, tied by a dotted line.
  const nodes = [...model.nodes];
  const edges = [...model.edges];
  model.notes.forEach((note, i) => {
    const id = `__note${i}`;
    nodes.push({ id, label: note.text, shape: 'note', classes: [], order: nodes.length, ...(model.nodes.find((n) => n.id === note.target)?.group ? { group: model.nodes.find((n) => n.id === note.target)!.group! } : {}) });
    const before = note.side === 'left' || note.side === 'top';
    edges.push({ from: before ? id : note.target, to: before ? note.target : id, line: 'dotted', start: 'none', end: 'none', minLen: 1, classes: ['__note'], order: edges.length });
  });

  const sized = new Map<string, Sized>();
  for (const n of nodes) {
    const isNote = n.shape === 'note';
    const base: BoxPaint = isNote ? st.note : st.node;
    const paint = nodePaint(n, base, ctx, st.font.weight);
    const f: TextFace = { ...face, weight: paint.fontWeight };
    if (n.shape === 'compartments') {
      sized.set(n.id, sizeCompartments(n, ctx, f, titleFace, labelFace, paint));
      continue;
    }
    const text = setText(n.label, f, st.node.maxWidth, ctx.measure);
    const tw = text.width + 2 * st.node.padX;
    const th = text.height + 2 * st.node.padY;
    let { w, h } = shapeSize(n.shape, tw, th, st.font.size);
    if (n.shape === 'bar' && sideways) [w, h] = [h, w];
    if (n.shape === 'rect' || n.shape === 'round') w = Math.max(w, st.font.size * 3.2);
    sized.set(n.id, { node: n, w, h, text, paint });
  }

  const layoutNodes: LayoutNodeIn[] = nodes.map((n) => {
    const s = sized.get(n.id)!;
    const extent = shapeExtent(n.shape);
    // A transition back to the node itself loops beside it, across the
    // ranks: room for the loop and its label is kept free there.
    let margin = 0;
    for (const e of edges) {
      if (e.from !== n.id || e.to !== n.id) continue;
      const r = Math.max((sideways ? s.w : s.h) * 0.45, st.font.size);
      const t = e.label ? setText(e.label, labelFace, st.node.maxWidth, ctx.measure) : undefined;
      margin = Math.max(margin, r * 1.4 + (t ? (sideways ? t.height : t.width) + st.font.labelSize * 0.5 : 0));
    }
    const sidePorts = n.shape === 'diamond' || n.shape === 'hexagon';
    return { id: n.id, w: s.w, h: s.h, ...(n.group ? { cluster: n.group } : {}), ...(extent ? { extent } : {}), ...(margin ? { margin } : {}), ...(sidePorts ? { sidePorts } : {}) };
  });
  const edgeLabels = new Map<number, SetText>();
  const layoutEdges: LayoutEdgeIn[] = edges.map((e, i) => {
    let label: { w: number; h: number } | undefined;
    if (e.label && e.line !== 'invisible') {
      const t = setText(e.label, labelFace, st.node.maxWidth, ctx.measure);
      edgeLabels.set(i, t);
      label = { w: t.width + st.font.labelSize * 0.6, h: t.height + st.font.labelSize * 0.3 };
    }
    return { id: i, from: e.from, to: e.to, minLen: e.minLen, ...(label ? { label } : {}), ...(e.line === 'invisible' ? { invisible: true } : {}) };
  });
  const groupTitles = new Map<string, SetText>();
  const clusters: CompoundClusterIn[] = model.groups.map((g) => {
    const t = setText(g.label, groupFace, st.node.maxWidth * 1.6, ctx.measure);
    groupTitles.set(g.id, t);
    return { id: g.id, ...(g.parent ? { parent: g.parent } : {}), ...(g.direction ? { direction: g.direction } : {}), titleW: g.label ? t.width : 0, titleH: g.label ? t.height + st.group.padding * 0.3 : 0 };
  });
  const lay = layeredCompound(layoutNodes, layoutEdges, clusters, {
    direction: model.direction,
    nodeSep: st.spacing.node,
    rankSep: st.spacing.rank,
    clusterPad: st.group.padding,
    ...nudgesOf(model, ctx),
  });

  // The title above, the background and the grid behind everything.
  const titleSet = title ? setText(title, { ...titleFace, size: st.font.titleSize }, Math.max(lay.width, st.node.maxWidth * 2), ctx.measure) : undefined;
  const margin = Math.max(st.edge.width, st.node.strokeWidth) * 2 + (st.background ? st.font.size : 0);
  const top = margin + (titleSet ? titleSet.height + st.font.size * 0.6 : 0);
  const W = Math.max(lay.width, titleSet?.width ?? 0) + 2 * margin;
  const H = lay.height + top + margin;
  const ox = margin + (W - 2 * margin - lay.width) / 2;
  const oy = top;
  const dr = new Drawing(st.font.family);
  paintGround(dr, st, W, H);
  if (titleSet) drawLines(dr, titleSet, W / 2, margin, 'middle', st.text, { ...titleFace, size: st.font.titleSize });

  // Groups, the outermost first.
  const depth = (id: string) => { let d = 0; for (let g = model.groups.find((x) => x.id === id); g?.parent; g = model.groups.find((x) => x.id === g!.parent)) d++; return d; };
  for (const g of [...model.groups].sort((a, b) => depth(a.id) - depth(b.id))) {
    const b = lay.clusters.get(g.id);
    if (!b) continue;
    const paint = nodePaint(undefined, st.group, ctx, st.font.titleWeight, g.style, g.classes);
    const x = ox + b.x;
    const y = oy + b.y;
    const outline = rectPath(x, y, b.w, b.h, st.group.radius);
    dr.path(outline, { fill: paint.fill, stroke: paint.stroke, width: paint.strokeWidth, dash: dashOf(paint.dash || st.group.dash, paint.strokeWidth) });
    const t = groupTitles.get(g.id)!;
    if (g.label) {
      const pad = st.group.padding;
      const tx = st.group.titleAlign === 'center' ? x + b.w / 2 : x + pad;
      drawLines(dr, t, tx, y + pad * 0.55, st.group.titleAlign === 'center' ? 'middle' : 'start', paint.text, groupFace);
    }
  }

  const geometry: GraphGeometry = { nodes: [], edges: [] };
  // Edges.
  const center = (id: string): Pt => { const b = lay.nodes.get(id)!; return { x: ox + b.x, y: oy + b.y }; };
  const dirOf = (d: Pt): Pt => d;
  edges.forEach((e, i) => {
    if (e.line === 'invisible') return;
    const isNote = e.classes.includes('__note');
    const ep = edgePaint(e, ctx);
    const width = e.line === 'thick' ? ep.width * 2.2 : ep.width;
    const paintEnd = { color: ep.color, width, paper: st.edge.labelBackground ?? st.background ?? '#ffffff', size: st.edge.capSize * (e.line === 'thick' ? 1.25 : 1), head: st.edge.arrowHead };
    if (e.from === e.to) {
      paintSelfLoop(dr, e, lay.nodes.get(e.from)!, ox, oy, paintEnd, edgeLabels.get(i), labelFace, st, sideways);
      return;
    }
    const r = lay.edges.get(i);
    if (!r) return;
    const shift = (p: Pt): Pt => ({ x: ox + p.x, y: oy + p.y });
    let pts: Pt[];
    const routing = isNote ? 'straight' : st.edge.routing;
    if (routing === 'orthogonal') pts = r.ortho.map(shift);
    else pts = [r.start, ...r.via, r.end].map(shift);
    const lt0 = edgeLabels.get(i);
    const first = shift(r.via[0] ?? r.end);
    geometry.edges.push({ from: e.from, to: e.to, points: pts, first, ...(lt0 && r.label ? { label: { ...shift(r.label), w: lt0.width + labelFace.size * 0.6, h: lt0.height + labelFace.size * 0.24 } } : {}) });
    const startInset = endInset(e.start, paintEnd.size, paintEnd.head);
    const endInsetPx = endInset(e.end, paintEnd.size, paintEnd.head);
    const tipStart = pts[0]!;
    const tipEnd = pts[pts.length - 1]!;
    const dirStart = routing === 'spline' ? neg(dirOf(r.startDir)) : unitTo(pts[1]!, pts[0]!);
    const dirEnd = routing === 'spline' ? dirOf(r.endDir) : unitTo(pts[pts.length - 2]!, pts[pts.length - 1]!);
    let line = inset(pts, true, endInsetPx);
    line = inset(line, false, startInset);
    if (routing === 'spline') {
      // The ends move along the ranks so the curve still meets them square.
      line = [...line];
      line[0] = { x: tipStart.x - dirStart.x * startInset, y: tipStart.y - dirStart.y * startInset };
      line[line.length - 1] = { x: tipEnd.x - dirEnd.x * endInsetPx, y: tipEnd.y - dirEnd.y * endInsetPx };
    }
    const d = routing === 'orthogonal' ? roundedPolyline(line, st.edge.cornerRadius) : routing === 'spline' ? splinePath(line, rankDir(r.direction ?? model.direction), r.startDir, r.endDir) : roundedPolyline(line, 0);
    dr.path(d, { stroke: ep.color, width, dash: e.line === 'dotted' || ep.dash ? [Math.max(2, width * 3), Math.max(2, width * 3)] : null, cap: 'butt', join: 'round' });
    drawEnd(dr, e.end, tipEnd, dirEnd, paintEnd);
    drawEnd(dr, e.start, tipStart, dirStart, paintEnd);
    const lt = edgeLabels.get(i);
    if (lt && r.label) {
      const at = shift(r.label);
      drawEdgeLabel(dr, lt, at, labelFace, st, ep.text);
    }
    for (const [text, tip, dir, end] of [[e.startLabel, tipStart, dirStart, e.start], [e.endLabel, tipEnd, dirEnd, e.end]] as const) {
      if (!text) continue;
      const reach = endReach(end, paintEnd.size) + st.font.labelSize * 0.4;
      const n = { x: -dir.y, y: dir.x };
      const t = setText(text, labelFace, st.node.maxWidth, ctx.measure);
      // Clear of the line beside it: half the label's own size across it, plus a gap.
      const gap = st.font.labelSize * 0.35;
      const off = Math.abs(n.x) * (t.width / 2 + gap) + Math.abs(n.y) * (t.height / 2 + gap);
      const p = { x: tip.x - dir.x * reach + n.x * off, y: tip.y - dir.y * reach + n.y * off };
      drawLines(dr, t, p.x, p.y - t.height / 2, 'middle', ep.text, labelFace);
    }
  });

  // Nodes.
  const boxes: DiagramNodeBox[] = [];
  for (const n of nodes) {
    const s = sized.get(n.id)!;
    const b = lay.nodes.get(n.id)!;
    const c = center(n.id);
    paintNode(dr, s, c.x - b.w / 2, c.y - b.h / 2, b.w, b.h, st, face, titleFace, labelFace);
    geometry.nodes.push({ id: n.id, shape: n.shape, x: c.x, y: c.y, w: b.w, h: b.h });
    if (!n.id.startsWith('__note')) boxes.push(nodeBox(n, c.x - b.w / 2, c.y - b.h / 2, b.w, b.h));
  }
  return { drawing: dr, width: W, height: H, geometry, nodes: boxes };
}

/** A drawn node as hosts read it (#1971, #1972). */
function nodeBox(n: GraphNode, x: number, y: number, w: number, h: number): DiagramNodeBox {
  const r = (v: number) => Math.round(v * 100) / 100;
  const label = n.label.replace(/<br\s*\/?>|\n/gi, ' ').replace(/\s+/g, ' ').trim() || n.id;
  // DOT's `URL`, D2's `link` and Mermaid's `click` alike.
  const link = n.link && safeDiagramLink(n.link) ? n.link.trim() : undefined;
  return {
    id: n.id, x: r(x), y: r(y), w: r(w), h: r(h), label,
    ...(link ? { link } : {}),
    ...(n.tooltip ? { tooltip: n.tooltip } : {}),
    ...(link && n.linkTarget ? { target: n.linkTarget } : {}),
  };
}

/** The layout hints that name a node of `model`, in px (#1972); the
 *  others are dropped, each with a `diagramStaleHint` warning. */
function nudgesOf(model: GraphModel, ctx: PaintContext): { nudge?: Map<string, Pt> } {
  const hints = ctx.nudge;
  if (!hints) return {};
  const ids = new Set(model.nodes.map((n) => n.id));
  const em = ctx.style.font.size;
  const out = new Map<string, Pt>();
  for (const [id, d] of Object.entries(hints)) {
    if (!ids.has(id)) { warnOnce(ctx, { kind: 'diagramStaleHint', name: id }); continue; }
    if (!Number.isFinite(d.x) || !Number.isFinite(d.y) || (d.x === 0 && d.y === 0)) continue;
    out.set(id, { x: d.x * em, y: d.y * em });
  }
  return out.size > 0 ? { nudge: out } : {};
}

const neg = (p: Pt): Pt => ({ x: -p.x, y: -p.y });
function unitTo(from: Pt, to: Pt): Pt {
  const l = Math.hypot(to.x - from.x, to.y - from.y) || 1;
  return { x: (to.x - from.x) / l, y: (to.y - from.y) / l };
}
function rankDir(d: GraphModel['direction']): Pt {
  return d === 'TB' ? { x: 0, y: 1 } : d === 'BT' ? { x: 0, y: -1 } : d === 'LR' ? { x: 1, y: 0 } : { x: -1, y: 0 };
}

function edgePaint(e: GraphEdge, ctx: PaintContext): { color: string; width: number; dash: boolean; text: string } {
  const st = ctx.style;
  const out = { color: st.edge.color, width: st.edge.width, dash: false, text: st.edge.text };
  for (const c of e.classes) {
    const k = st.classes[c];
    if (k?.edge) {
      if (k.edge.color) out.color = k.edge.color;
      if (k.edge.width !== undefined) out.width = k.edge.width;
      if (k.edge.dash !== undefined) out.dash = k.edge.dash;
    }
  }
  if (e.style) {
    if (st.sourceStyles === 'honour') {
      if (e.style.stroke) out.color = e.style.stroke;
      if (e.style.strokeWidth !== undefined) out.width = e.style.strokeWidth;
      if (e.style.dash) out.dash = true;
      if (e.style.color) out.text = e.style.color;
    } else if (st.sourceStyles === 'classes') warnOnce(ctx, { kind: 'diagramStyleIgnored' });
  }
  return out;
}

export function paintGround(dr: Drawing, st: DiagramPaintStyle, W: number, H: number): void {
  if (st.background) dr.path(rectPath(0, 0, W, H, 0), { fill: st.background });
  if (st.grid && st.grid.step > 1) {
    let d = '';
    for (let x = st.grid.step; x < W; x += st.grid.step) d += `M${x.toFixed(2)} 0V${H.toFixed(2)}`;
    for (let y = st.grid.step; y < H; y += st.grid.step) d += `M0 ${y.toFixed(2)}H${W.toFixed(2)}`;
    dr.path(d, { stroke: st.grid.color, width: Math.max(0.3, st.edge.width * 0.5) });
  }
}

/** Lines of words: centred on `x` (or starting there), the first line's
 *  top at `top`. */
export function drawLines(dr: Drawing, t: SetText, x: number, top: number, anchor: 'start' | 'middle' | 'end', color: string, face: TextFace): void {
  t.lines.forEach((line, i) => {
    dr.text(x, top + t.ascent + i * t.lineHeight, line, { size: face.size, color, weight: face.weight, italic: face.italic ?? false, anchor, family: face.family });
  });
}

function drawEdgeLabel(dr: Drawing, t: SetText, at: Pt, face: TextFace, st: DiagramPaintStyle, color: string): void {
  const padX = face.size * 0.3;
  const padY = face.size * 0.12;
  if (st.edge.labelBackground) {
    dr.path(rectPath(at.x - t.width / 2 - padX, at.y - t.height / 2 - padY, t.width + 2 * padX, t.height + 2 * padY, face.size * 0.2), { fill: st.edge.labelBackground });
  }
  drawLines(dr, t, at.x, at.y - t.height / 2, 'middle', color, face);
}

function paintSelfLoop(dr: Drawing, e: GraphEdge, b: { x: number; y: number; w: number; h: number }, ox: number, oy: number, p: { color: string; width: number; paper: string; size: number; head: 'filled' | 'open' | 'line' }, label: SetText | undefined, face: TextFace, st: DiagramPaintStyle, sideways: boolean): void {
  if (sideways) {
    // Ranks run across: the loop stands above the node, out of their way.
    const y = oy + b.y - b.h / 2;
    const x0 = ox + b.x - b.w * 0.2;
    const x1 = ox + b.x + b.w * 0.2;
    const r = Math.max(b.w * 0.2, st.font.size);
    const d = `M${x0} ${y}C${x0 - r} ${y - r * 1.6} ${x1 + r} ${y - r * 1.6} ${x1} ${y - st.edge.capSize * 0.8}`;
    dr.path(d, { stroke: p.color, width: p.width, dash: e.line === 'dotted' ? [p.width * 3, p.width * 3] : null });
    drawEnd(dr, e.end, { x: x1, y }, { x: 0, y: 1 }, p);
    if (label) drawLines(dr, label, ox + b.x, y - r * 1.3 - face.size * 0.3 - label.height, 'middle', st.edge.text, face);
    return;
  }
  const x = ox + b.x + b.w / 2;
  const y0 = oy + b.y - b.h * 0.25;
  const y1 = oy + b.y + b.h * 0.25;
  const r = Math.max(b.h * 0.45, st.font.size);
  const d = `M${x} ${y0}C${x + r * 1.6} ${y0 - r} ${x + r * 1.6} ${y1 + r} ${x + st.edge.capSize * 0.8} ${y1}`;
  dr.path(d, { stroke: p.color, width: p.width, dash: e.line === 'dotted' ? [p.width * 3, p.width * 3] : null });
  drawEnd(dr, e.end, { x, y: y1 }, { x: -1, y: 0 }, p);
  if (label) drawLines(dr, label, x + r * 1.3 + face.size * 0.3, oy + b.y - label.height / 2, 'start', st.edge.text, face);
}

function paintNode(dr: Drawing, s: Sized, x: number, y: number, w: number, h: number, st: DiagramPaintStyle, face: TextFace, titleFace: TextFace, labelFace: TextFace): void {
  const n = s.node;
  const p = s.paint;
  const shape: NodeShape = n.shape;
  if (shape === 'start' || shape === 'bar') {
    const o = shapeOutline(shape, x, y, w, h, 0);
    dr.path(o.outline, { fill: st.edge.color });
    return;
  }
  if (shape === 'end') {
    const o = shapeOutline('circle', x, y, w, h, 0);
    dr.path(o.outline, { fill: st.edge.labelBackground ?? '#ffffff', stroke: st.edge.color, width: st.edge.width * 1.2 });
    const r = w * 0.28;
    dr.path(shapeOutline('circle', x + w / 2 - r, y + h / 2 - r, 2 * r, 2 * r, 0).outline, { fill: st.edge.color });
    return;
  }
  const o = shapeOutline(shape === 'compartments' ? 'rect' : shape, x, y, w, h, shape === 'rect' || shape === 'compartments' ? st.node.radius : st.node.radius);
  if (st.node.shadow) dr.path(shapeOutline(shape === 'compartments' ? 'rect' : shape, x + 2, y + 2, w, h, st.node.radius).outline, { fill: '#000000', opacity: 0.12 });
  const dash = dashOf(p.dash, p.strokeWidth);
  if (st.sketch && o.points) {
    dr.path(o.outline, { fill: p.fill });
    dr.path(sketchPath(o.points, true, hash(n.id), p.strokeWidth * 1.4 + 0.8), { stroke: p.stroke, width: p.strokeWidth, cap: 'round' });
  } else {
    dr.path(o.outline, { fill: p.fill, stroke: p.stroke, width: p.strokeWidth, dash, join: 'round' });
  }
  if (o.lines) dr.path(o.lines, { stroke: p.stroke, width: p.strokeWidth });
  if (s.boxes) {
    paintCompartments(dr, s, x, y, w, st, titleFace, labelFace);
    return;
  }
  const f = { ...face, weight: p.fontWeight };
  const cy = shape === 'cylinder' ? y + h / 2 + Math.min(h * 0.18, w * 0.08) / 2 : shape === 'document' ? y + h / 2 - h * 0.05 : y + h / 2;
  drawLines(dr, s.text, x + w / 2, cy - s.text.height / 2, 'middle', p.text, f);
}

function hash(s: string): number {
  let h = 2166136261;
  for (let i = 0; i < s.length; i++) h = Math.imul(h ^ s.charCodeAt(i), 16777619);
  return h >>> 0;
}

// ------------------------------------------------- class and ER boxes

function sizeCompartments(n: GraphNode, ctx: PaintContext, face: TextFace, titleFace: TextFace, labelFace: TextFace, paint: NodePaint): Sized {
  const st = ctx.style;
  const padX = st.node.padX * 0.8;
  const padY = st.node.padY * 0.6;
  const title = setText(n.label, titleFace, st.node.maxWidth * 1.5, ctx.measure);
  const annotation = n.annotation ? setText(`«${n.annotation}»`, { ...labelFace, italic: true }, st.node.maxWidth * 1.5, ctx.measure) : undefined;
  const rows: NonNullable<Sized['boxes']>['rows'] = [];
  let colWidths: number[] | undefined;
  for (const comp of n.compartments ?? []) {
    const list: NonNullable<Sized['boxes']>['rows'][number] = [];
    for (const row of comp) {
      const f = { ...labelFace, ...(row.italic ? { italic: true } : {}) };
      if (row.cells) {
        const cells = row.cells.map((c) => ({ text: c, w: c ? ctx.measure(c, f) : 0 }));
        colWidths = colWidths ?? [];
        cells.forEach((c, i) => { colWidths![i] = Math.max(colWidths![i] ?? 0, c.w); });
        list.push({ text: setText(row.text, f, 1e6, ctx.measure), cells, ...(row.italic ? { italic: true } : {}) });
      } else {
        list.push({ text: setText(row.text, f, st.node.maxWidth * 2, ctx.measure), ...(row.italic ? { italic: true } : {}) });
      }
    }
    rows.push(list);
  }
  const gap = labelFace.size * 1.1;
  const cellsWidth = colWidths ? colWidths.reduce((a, w) => a + w, 0) + gap * Math.max(0, colWidths.filter((w) => w > 0).length - 1) : 0;
  let w = Math.max(title.width, annotation?.width ?? 0, cellsWidth);
  let h = title.height + (annotation?.height ?? 0) + 2 * padY;
  for (const list of rows) {
    if (n.compartments && list.length === 0 && n.compartments.length > 1) { h += padY; continue; }
    h += padY * 2;
    for (const r of list) { w = Math.max(w, r.cells ? cellsWidth : r.text.width); h += r.text.height; }
  }
  w += 2 * padX;
  return { node: n, w: Math.max(w, st.font.size * 5), h, text: title, boxes: { title, ...(annotation ? { annotation } : {}), rows, ...(colWidths ? { colWidths } : {}) }, paint };
}

function paintCompartments(dr: Drawing, s: Sized, x: number, y: number, w: number, st: DiagramPaintStyle, titleFace: TextFace, labelFace: TextFace): void {
  const b = s.boxes!;
  const padX = st.node.padX * 0.8;
  const padY = st.node.padY * 0.6;
  let cy = y + padY;
  if (b.annotation) {
    drawLines(dr, b.annotation, x + w / 2, cy, 'middle', s.paint.text, { ...labelFace, italic: true });
    cy += b.annotation.height;
  }
  drawLines(dr, b.title, x + w / 2, cy, 'middle', s.paint.text, titleFace);
  cy += b.title.height + padY;
  const gap = labelFace.size * 1.1;
  const multi = (s.node.compartments?.length ?? 0) > 1;
  for (const list of b.rows) {
    dr.path(`M${x} ${cy}H${x + w}`, { stroke: s.paint.stroke, width: s.paint.strokeWidth });
    if (list.length === 0 && multi) { cy += padY; continue; }
    cy += padY;
    for (const r of list) {
      const f = { ...labelFace, ...(r.italic ? { italic: true } : {}) };
      if (r.cells && b.colWidths) {
        let cx = x + padX;
        r.cells.forEach((c, i) => {
          if (c.text) dr.text(cx, cy + r.text.ascent, c.text, { size: f.size, color: s.paint.text, weight: i === 2 ? 600 : f.weight, family: f.family, italic: i === 3 });
          const cw = b.colWidths![i] ?? 0;
          if (cw > 0) cx += cw + gap;
        });
      } else {
        drawLines(dr, r.text, x + padX, cy, 'start', s.paint.text, f);
      }
      cy += r.text.height;
    }
    cy += padY;
  }
}
