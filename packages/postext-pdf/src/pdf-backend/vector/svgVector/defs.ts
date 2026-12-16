// SVG `<defs>` resolution for gradients (`<linearGradient>`, `<radialGradient>`)
// and luminance `<mask>` elements (#2288, #2293).

import type { PathSeg, VectorClip, VectorGradient, VectorGradientStop, VectorMask } from '../svgVector.js';
import { type Matrix, unsupported, mul, parseTransform, lengthScale } from './geometry.js';
import { type Style, ROOT_STYLE, parseLength, parseNumberOrPercent, parsePaint } from './style.js';
import { type XmlEl, localName } from './xml.js';
import type { Walker } from './walk.js';

export function hrefOf(el: XmlEl): string | undefined {
  return el.attrs['href'] ?? el.attrs['xlink:href'];
}

function applyPt(m: Matrix, x: number, y: number): [number, number] {
  return [m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]];
}

export function segsBounds(segs: PathSeg[]): [number, number, number, number] {
  let minX = Infinity, minY = Infinity, maxX = -Infinity, maxY = -Infinity;
  const pt = (x: number, y: number) => {
    if (x < minX) minX = x;
    if (y < minY) minY = y;
    if (x > maxX) maxX = x;
    if (y > maxY) maxY = y;
  };
  for (const s of segs) {
    if (s[0] === 'M' || s[0] === 'L') pt(s[1], s[2]);
    else if (s[0] === 'C') {
      pt(s[1], s[2]);
      pt(s[3], s[4]);
      pt(s[5], s[6]);
    }
  }
  if (!Number.isFinite(minX)) return [0, 0, 0, 0];
  return [minX, minY, maxX, maxY];
}

function transformBbox(b: [number, number, number, number], m: Matrix): [number, number, number, number] {
  const pts = [
    applyPt(m, b[0], b[1]),
    applyPt(m, b[2], b[1]),
    applyPt(m, b[2], b[3]),
    applyPt(m, b[0], b[3]),
  ];
  let minX = Infinity, minY = Infinity, maxX = -Infinity, maxY = -Infinity;
  for (const [x, y] of pts) {
    if (x < minX) minX = x;
    if (y < minY) minY = y;
    if (x > maxX) maxX = x;
    if (y > maxY) maxY = y;
  }
  return [minX, minY, maxX, maxY];
}

function parseStopStyle(el: XmlEl): { hex: string; alpha: number } {
  let colorStr = el.attrs['stop-color'];
  let opacityStr = el.attrs['stop-opacity'];
  if (el.attrs['style']) {
    for (const decl of el.attrs['style'].split(';')) {
      const colon = decl.indexOf(':');
      if (colon < 0) continue;
      const k = decl.slice(0, colon).trim().toLowerCase();
      const v = decl.slice(colon + 1).trim().replace(/\s*!important$/i, '');
      if (k === 'stop-color') colorStr = v;
      else if (k === 'stop-opacity') opacityStr = v;
    }
  }
  const p = colorStr ? parsePaint(colorStr) : { hex: '#000000', alpha: 1 };
  if (p === 'none' || p === 'currentColor' || 'url' in p) return { hex: '#000000', alpha: 0 };
  const stopOp = opacityStr !== undefined ? Math.max(0, Math.min(1, parseNumberOrPercent(opacityStr, 1))) : 1;
  return { hex: p.hex, alpha: p.alpha * stopOp };
}

export function resolveGradient(
  w: Walker,
  id: string,
  localBbox: [number, number, number, number],
  ctm: Matrix,
  alphaMultiplier: number,
): VectorGradient {
  const chain: XmlEl[] = [];
  const seen = new Set<string>();
  let cur: XmlEl | undefined = w.byId.get(id);
  while (cur && chain.length < 8) {
    const loc = localName(cur.name).local;
    if (loc !== 'linearGradient' && loc !== 'radialGradient') unsupported(`paint server ${loc}`);
    chain.push(cur);
    const h = hrefOf(cur);
    const nextId = h?.startsWith('#') ? h.slice(1) : undefined;
    if (!nextId || seen.has(nextId)) break;
    seen.add(nextId);
    cur = w.byId.get(nextId);
  }
  if (chain.length === 0) unsupported(`gradient #${id}`);
  const first = chain[0]!;
  const kind = localName(first.name).local === 'radialGradient' ? 'radial' : 'linear';
  const attr = (name: string): string | undefined => {
    for (const node of chain) {
      if (node.attrs[name] !== undefined) return node.attrs[name];
    }
    return undefined;
  };
  let stopOwner: XmlEl | undefined;
  for (const node of chain) {
    if (node.children.some((c) => localName(c.name).local === 'stop')) {
      stopOwner = node;
      break;
    }
  }
  const stops: VectorGradientStop[] = [];
  for (const c of stopOwner?.children ?? []) {
    if (localName(c.name).local !== 'stop') continue;
    const offset = Math.max(0, Math.min(1, parseNumberOrPercent(c.attrs['offset'] ?? '0', 0)));
    const { hex, alpha } = parseStopStyle(c);
    stops.push({ offset, hex, alpha });
  }
  if (stops.length === 0) unsupported(`empty gradient #${id}`);
  stops.sort((a, b) => a.offset - b.offset);

  const units = attr('gradientUnits') ?? 'objectBoundingBox';
  const gt = parseTransform(attr('gradientTransform'));
  const [bx0, by0, bx1, by1] = localBbox;
  const bw = Math.max(1e-6, bx1 - bx0);
  const bh = Math.max(1e-6, by1 - by0);
  const spaceM: Matrix = units === 'userSpaceOnUse'
    ? mul(ctm, gt)
    : mul(ctm, mul([bw, 0, 0, bh, bx0, by0], gt));

  const val = (name: string, def: number): number => {
    const raw = attr(name);
    if (raw === undefined) return def;
    return units === 'userSpaceOnUse' ? parseLength(raw, def) : parseNumberOrPercent(raw, def);
  };

  let coords: number[];
  if (kind === 'linear') {
    const x1 = val('x1', 0);
    const y1 = val('y1', 0);
    const x2 = val('x2', units === 'userSpaceOnUse' ? bw : 1);
    const y2 = val('y2', 0);
    const [p0x, p0y] = applyPt(spaceM, x1, y1);
    const [p1x, p1y] = applyPt(spaceM, x2, y2);
    coords = [p0x, p0y, p1x, p1y];
  } else {
    const cx = val('cx', 0.5);
    const cy = val('cy', 0.5);
    const r = val('r', 0.5);
    const fx = val('fx', cx);
    const fy = val('fy', cy);
    const [pcx, pcy] = applyPt(spaceM, cx, cy);
    const [pfx, pfy] = applyPt(spaceM, fx, fy);
    const pr = Math.max(1e-4, r * lengthScale(spaceM));
    coords = [pfx, pfy, 0, pcx, pcy, pr];
  }

  return {
    kind,
    coords,
    stops,
    alpha: alphaMultiplier,
    bbox: transformBbox(localBbox, ctm),
  };
}

export function resolveMask(
  w: Walker,
  attrs: Record<string, string>,
  ctm: Matrix,
  walkFn: (sub: Walker, el: XmlEl, m: Matrix, style: Style, clips: VectorClip[]) => void,
  localBbox?: [number, number, number, number],
): VectorMask | undefined {
  const raw = attrs['mask'];
  if (raw === undefined) return undefined;
  const v = raw.trim();
  if (v === '' || v === 'none') return undefined;
  const m = /^url\(\s*['"]?#([^'")\s]+)['"]?\s*\)$/.exec(v);
  if (!m) unsupported(`mask ${v}`);
  const target = w.byId.get(m[1]!);
  if (!target || localName(target.name).local !== 'mask') unsupported('mask target');
  const contentUnits = target.attrs['maskContentUnits'] ?? 'userSpaceOnUse';
  let maskM = ctm;
  if (contentUnits === 'objectBoundingBox' && localBbox) {
    const [bx0, by0, bx1, by1] = localBbox;
    maskM = mul(ctm, [Math.max(1e-6, bx1 - bx0), 0, 0, Math.max(1e-6, by1 - by0), bx0, by0]);
  }
  const sub: Walker = { byId: w.byId, shapes: [], depth: w.depth + 1, fonts: w.fonts, probe: w.probe };
  for (const child of target.children) walkFn(sub, child, maskM, ROOT_STYLE, []);
  if (sub.shapes.length === 0) return undefined;
  let bbox: [number, number, number, number];
  if (localBbox) {
    bbox = transformBbox(localBbox, ctm);
  } else {
    let minX = Infinity, minY = Infinity, maxX = -Infinity, maxY = -Infinity;
    for (const item of sub.shapes) {
      if (item.kind === 'path') {
        const b = segsBounds(item.segs);
        if (b[0] < minX) minX = b[0];
        if (b[1] < minY) minY = b[1];
        if (b[2] > maxX) maxX = b[2];
        if (b[3] > maxY) maxY = b[3];
      }
    }
    bbox = Number.isFinite(minX) ? [minX, minY, maxX, maxY] : [0, 0, 100, 100];
  }
  return { items: sub.shapes, bbox };
}
