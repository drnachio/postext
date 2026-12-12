// Mind maps (#1969): the root in the middle, its branches shared out to
// the right and the left so both sides hold about as much, each side a
// tidy tree growing outwards. A branch keeps one colour from the root to
// its leaves; its lines thin as they go out. Plain nodes past the first
// ring are words on a rule, as Mermaid draws them.
import type { MindmapModel, MindmapNode } from '../model.js';
import { setText, type SetText, type TextFace } from '../text.js';
import { Drawing, ellipsePath, f, polygonPath, rectPath, type Pt } from './drawing.js';
import { drawLines, paintGround, warnOnce } from './graph.js';
import { colorAt, head, onColor, type ChartContext } from './charts.js';
import { tintHex } from '../style.js';

type Out = { drawing: Drawing; width: number; height: number };

interface Placed {
  node: MindmapNode;
  depth: number;
  branch: number;
  text: SetText;
  face: TextFace;
  w: number;
  h: number;
  /** Subtree height. */
  span: number;
  x: number;
  y: number;
  side: 1 | -1;
  children: Placed[];
}

export function paintMindmap(model: MindmapModel, ctx: ChartContext, title?: string): Out {
  const st = ctx.style;
  const fs = st.font.size;
  const dr = new Drawing(st.font.family);
  if (!model.root) {
    warnOnce(ctx, { kind: 'chartDataMissing' });
    paintGround(dr, st, fs * 4, fs * 2);
    return { drawing: dr, width: fs * 4, height: fs * 2 };
  }
  const faceAt = (depth: number): TextFace => ({
    family: st.font.family,
    size: depth === 0 ? st.font.titleSize : depth === 1 ? st.font.size : st.font.labelSize,
    weight: depth <= 1 ? st.font.titleWeight : st.font.weight,
  });
  const vGap = fs * 0.45;
  const hGap = fs * 2.2;
  const size = (node: MindmapNode, depth: number, branch: number, side: 1 | -1): Placed => {
    const face = faceAt(depth);
    const text = setText(node.label, face, depth === 0 ? fs * 8 : st.node.maxWidth * 0.8, ctx.measure);
    const plain = node.shape === 'default' && depth >= 2;
    const padX = plain ? fs * 0.15 : st.node.padX * (node.shape === 'circle' ? 0.6 : 0.8);
    const padY = plain ? fs * 0.2 : st.node.padY;
    let w = text.width + 2 * padX;
    let h = text.height + 2 * padY;
    const shape = depth === 0 && node.shape === 'default' ? 'round' : node.shape;
    if (shape === 'circle') { w = h = Math.max(w, h, fs * 2.4); }
    if (shape === 'cloud' || shape === 'bang') { w *= 1.25; h *= 1.45; }
    if (shape === 'hexagon') w += h * 0.5;
    if (node.icon) warnOnce(ctx, { kind: 'diagramStyleIgnored', name: `::icon(${node.icon})` });
    const p: Placed = { node, depth, branch, text, face, w, h, span: h, x: 0, y: 0, side, children: [] };
    p.children = node.children.map((c) => size(c, depth + 1, branch, side));
    const kids = p.children.reduce((a, c) => a + c.span, 0) + vGap * Math.max(0, p.children.length - 1);
    p.span = Math.max(h, kids);
    return p;
  };
  const rootNode = model.root;
  const root = size(rootNode, 0, -1, 1);
  // Branches shared out: each to the side holding less so far.
  const sides: { right: Placed[]; left: Placed[] } = { right: [], left: [] };
  let rightH = 0;
  let leftH = 0;
  root.children.forEach((c, i) => {
    const goRight = rightH <= leftH;
    const placed = size(c.node, 1, i, goRight ? 1 : -1);
    if (goRight) { sides.right.push(placed); rightH += placed.span + vGap * 2; } else { sides.left.push(placed); leftH += placed.span + vGap * 2; }
  });
  const sideH = (list: Placed[]) => list.reduce((a, c) => a + c.span, 0) + vGap * 2 * Math.max(0, list.length - 1);
  const totalH = Math.max(root.h, sideH(sides.right), sideH(sides.left));
  // Place a subtree: `edge` is the x of its inner side.
  const place = (p: Placed, edge: number, top: number) => {
    p.y = top + (p.span - p.h) / 2;
    p.x = p.side === 1 ? edge : edge - p.w;
    const kids = p.children.reduce((a, c) => a + c.span, 0) + vGap * Math.max(0, p.children.length - 1);
    let y = top + (p.span - kids) / 2;
    const next = p.side === 1 ? p.x + p.w + hGap : p.x - hGap;
    for (const c of p.children) { place(c, next, y); y += c.span + vGap; }
  };
  root.x = 0;
  root.y = (totalH - root.h) / 2;
  const stack = (list: Placed[], edge: number) => {
    let y = (totalH - sideH(list)) / 2;
    for (const c of list) { place(c, edge, y); y += c.span + vGap * 2; }
  };
  stack(sides.right, root.w + hGap);
  stack(sides.left, -hGap);
  root.children = [...sides.right, ...sides.left];
  // Bounds, then shift everything into view.
  let minX = 0;
  let maxX = root.w;
  const walk = (p: Placed, fn: (q: Placed) => void) => { fn(p); for (const c of p.children) walk(c, fn); };
  walk(root, (q) => { minX = Math.min(minX, q.x); maxX = Math.max(maxX, q.x + q.w); });
  const titleFace: TextFace = { family: st.font.family, size: st.font.titleSize, weight: st.font.titleWeight };
  const margin = fs * 0.4;
  const W = maxX - minX + 2 * margin;
  const titleH = title ? setText(title, titleFace, W, ctx.measure).height + fs * 0.6 : 0;
  const H = titleH + totalH + 2 * margin;
  paintGround(dr, st, W, H);
  const top = head(ctx, dr, title, W, fs * 0.3);
  const ox = margin - minX;
  const oy = top + margin * 0.5;
  const colorOf = (p: Placed) => (p.depth === 0 ? colorAt(ctx, 0) : colorAt(ctx, p.branch + 1));
  const attach = (p: Placed, outer: boolean): Pt => {
    const plain = p.node.shape === 'default' && p.depth >= 2;
    const right = outer ? p.side === 1 : p.side === -1;
    const x = ox + (p.depth === 0 ? (outer ? (right ? p.x + p.w : p.x) : p.x) : right ? p.x + p.w : p.x);
    return { x, y: oy + p.y + (plain ? p.h : p.h / 2) };
  };
  // Lines first, then the nodes over them.
  walk(root, (p) => {
    for (const c of p.children) {
      const a = p.depth === 0 ? { x: ox + p.x + (c.side === 1 ? p.w : 0), y: oy + p.y + p.h / 2 } : attach(p, true);
      const b = attach(c, false);
      const mx = (a.x + b.x) / 2;
      const width = Math.max(st.edge.width, st.edge.width * (3.2 - c.depth));
      dr.path(`M${f(a.x)} ${f(a.y)}C${f(mx)} ${f(a.y)} ${f(mx)} ${f(b.y)} ${f(b.x)} ${f(b.y)}`, { stroke: colorOf(c), width, cap: 'round' });
    }
  });
  walk(root, (p) => paintNode(dr, p, ox + p.x, oy + p.y, colorOf(p), ctx));
  return { drawing: dr, width: W, height: H };
}

function paintNode(dr: Drawing, p: Placed, x: number, y: number, color: string, ctx: ChartContext): void {
  const st = ctx.style;
  const { w, h } = p;
  const shape = p.depth === 0 && p.node.shape === 'default' ? 'round' : p.node.shape;
  let fill: string | null = p.depth === 0 ? color : p.depth === 1 ? tintHex(color, 0.22) : tintHex(color, 0.1);
  let stroke: string | null = p.depth === 0 ? null : color;
  let text = p.depth === 0 ? onColor(color) : st.text;
  for (const c of p.node.classes) {
    const k = ctx.style.classes[c]?.node;
    if (!k) { warnOnce(ctx, { kind: 'diagramUnknownClass', name: c }); continue; }
    if (k.fill !== undefined) fill = k.fill;
    if (k.stroke !== undefined) stroke = k.stroke;
    if (k.text !== undefined) text = k.text;
  }
  const width = st.node.strokeWidth;
  const cx = x + w / 2;
  const cy = y + h / 2;
  if (shape === 'default') {
    dr.path(`M${f(x)} ${f(y + h)}H${f(x + w)}`, { stroke: color, width: Math.max(st.edge.width, st.edge.width * (3.2 - p.depth)), cap: 'round' });
  } else if (shape === 'circle') {
    dr.path(ellipsePath(cx, cy, w / 2, h / 2), { fill, stroke, width });
  } else if (shape === 'hexagon') {
    const s = h * 0.3;
    dr.path(polygonPath([{ x: x + s, y }, { x: x + w - s, y }, { x: x + w, y: cy }, { x: x + w - s, y: y + h }, { x: x + s, y: y + h }, { x, y: cy }]), { fill, stroke, width, join: 'round' });
  } else if (shape === 'cloud') {
    dr.path(cloudPath(cx, cy, w / 2, h / 2), { fill, stroke, width, join: 'round' });
  } else if (shape === 'bang') {
    dr.path(bangPath(cx, cy, w / 2, h / 2), { fill, stroke, width, join: 'round' });
  } else {
    dr.path(rectPath(x, y, w, h, shape === 'rect' ? Math.min(st.node.radius, 1) : Math.max(st.node.radius, h * 0.3)), { fill, stroke, width });
  }
  const plain = shape === 'default';
  drawLines(dr, p.text, cx, plain ? y + h - p.text.height - p.face.size * 0.25 : cy - p.text.height / 2, 'middle', text, p.face);
}

/** A cloud: bumps around an ellipse. */
function cloudPath(cx: number, cy: number, rx: number, ry: number): string {
  const n = 9;
  const pts: Pt[] = Array.from({ length: n }, (_, i) => {
    const a = (i / n) * Math.PI * 2;
    return { x: cx + rx * 0.86 * Math.cos(a), y: cy + ry * 0.8 * Math.sin(a) };
  });
  let d = `M${f(pts[0]!.x)} ${f(pts[0]!.y)}`;
  for (let i = 0; i < n; i++) {
    const b = pts[(i + 1) % n]!;
    const am = ((i + 0.5) / n) * Math.PI * 2;
    const c = { x: cx + rx * 1.12 * Math.cos(am), y: cy + ry * 1.12 * Math.sin(am) };
    d += `Q${f(c.x)} ${f(c.y)} ${f(b.x)} ${f(b.y)}`;
  }
  return `${d}Z`;
}

/** A bang: a burst of points around an ellipse. */
function bangPath(cx: number, cy: number, rx: number, ry: number): string {
  const n = 14;
  const pts: Pt[] = [];
  for (let i = 0; i < n * 2; i++) {
    const a = (i / (n * 2)) * Math.PI * 2;
    const r = i % 2 === 0 ? 1 : 0.82;
    pts.push({ x: cx + rx * r * Math.cos(a), y: cy + ry * r * Math.sin(a) });
  }
  return polygonPath(pts);
}
