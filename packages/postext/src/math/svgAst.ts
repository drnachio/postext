// Direct LiteElement AST traversal and lightweight serialization for MathJax's
// SVG output: avoids outerHTML stringification + regex HTML/attribute parsing.
import type { MathPath, MathText, MathViewBox } from './types.js';
import {
  IDENTITY,
  multiply,
  parseSvgTransform,
  transformPath,
  type AffineMatrix,
} from './pathTransform.js';
import { ownStrokeWidth, shapeOutlines } from './strokes.js';

/** Minimal shape of MathJax's `LiteElement` / `LiteText` AST nodes so we walk
 *  the converter's tree directly without importing `mathjax-full`. */
export interface LiteTextNode {
  kind: '#text' | '#comment';
  value: string;
}

export interface LiteElementNode {
  kind: string;
  attributes: Record<string, string>;
  children: LiteNode[];
  styles?: { get(name: string): string } | null;
}

export type LiteNode = LiteElementNode | LiteTextNode;

export interface ParsedSvg {
  viewBox: MathViewBox;
  widthPx: number;
  heightPx: number;
  /** Below the baseline, in px (MathJax's negated `vertical-align`). */
  depthPx: number;
  paths: MathPath[];
  /** MathJax's `<text>` elements re-serialised with their whole transform in
   *  the root's user space (used for full-width formulas). */
  texts: string[];
  fallbackText?: MathText[];
  error?: string;
}

const EX_RE = /^\s*(-?\d*\.?\d+)ex\s*$/;
const PERCENT_RE = /^\s*(-?\d*\.?\d+)%\s*$/;
const VIEWPORT_PX_RE = /^\s*(-?\d*\.?\d+)(px)?\s*$/;
const VERTICAL_ALIGN_EX_RE = /(?:^|;)\s*vertical-align:\s*(-?\d*\.?\d+)ex/;
const MIN_WIDTH_EX_RE = /(?:^|;)\s*min-width:\s*(-?\d*\.?\d+)ex/;
const SPLIT_WS_COMMA_RE = /[\s,]+/;
const MJX_DASHED_RE = /\bmjx-dashed\b/;
const MJX_DOTTED_RE = /\bmjx-dotted\b/;
const RULE_WIDTH = 70;

function isLiteElement(node: LiteNode): node is LiteElementNode {
  return node.kind !== '#text' && node.kind !== '#comment' && Array.isArray((node as LiteElementNode).children);
}

/** Locate the `<svg>` `LiteElement` inside MathJax's `<mjx-container>`. */
export function findSvgElement(node: unknown): LiteElementNode | null {
  if (!node || typeof node !== 'object') return null;
  const n = node as LiteNode;
  if (!isLiteElement(n)) return null;
  if (n.kind === 'svg') return n;
  const children = n.children;
  for (let i = 0; i < children.length; i++) {
    const found = findSvgElement(children[i]);
    if (found) return found;
  }
  return null;
}

function parseExValue(attr: string | undefined): number | null {
  if (!attr) return null;
  const m = EX_RE.exec(attr);
  return m ? Number(m[1]) : null;
}

function parseStyleEx(el: LiteElementNode, property: 'vertical-align' | 'min-width'): number | null {
  const fromObj = el.styles ? el.styles.get(property) : '';
  if (fromObj) return parseExValue(fromObj);
  const style = el.attributes['style'];
  if (!style) return null;
  const m = (property === 'vertical-align' ? VERTICAL_ALIGN_EX_RE : MIN_WIDTH_EX_RE).exec(style);
  return m ? Number(m[1]) : null;
}

/** A length of a nested `<svg>`'s viewport, in the user units of the
 *  viewport it sits in (`ref` for a percentage). */
function viewportLength(attr: string | undefined, ref: number): number | undefined {
  if (attr === undefined) return undefined;
  const pct = PERCENT_RE.exec(attr);
  if (pct) return (Number(pct[1]) / 100) * ref;
  const m = VIEWPORT_PX_RE.exec(attr);
  return m ? Number(m[1]) : undefined;
}

/** The transform a nested `<svg>` establishes: its viewBox fitted into its
 *  viewport under `preserveAspectRatio` (SVG 1.1 §7.8). */
function viewportMatrix(
  viewBox: readonly number[],
  x: number,
  y: number,
  width: number,
  height: number,
  preserveAspectRatio: string | undefined,
): AffineMatrix {
  const [vx = 0, vy = 0, vw = 0, vh = 0] = viewBox;
  if (!(vw > 0) || !(vh > 0)) return [1, 0, 0, 1, x, y];
  const [align = 'xMidYMid', meetOrSlice = 'meet'] = (preserveAspectRatio ?? '').trim().split(/\s+/).filter(Boolean);
  let sx = width / vw;
  let sy = height / vh;
  let tx = x;
  let ty = y;
  if (align !== 'none') {
    const s = meetOrSlice === 'slice' ? Math.max(sx, sy) : Math.min(sx, sy);
    sx = s;
    sy = s;
    const ax = align.slice(0, 4);
    const ay = align.slice(4, 8);
    if (ax === 'xMid') tx += (width - vw * s) / 2;
    else if (ax === 'xMax') tx += width - vw * s;
    if (ay === 'YMid') ty += (height - vh * s) / 2;
    else if (ay === 'YMax') ty += height - vh * s;
  }
  return [sx, 0, 0, sy, tx - vx * sx, ty - vy * sy];
}

/** Normalize MathJax's table rule `<line data-line>` / `<rect data-frame>`
 *  attributes in-place on the `LiteElement` (idempotent; mirrors
 *  `normalizeTableRules` in `strokes.ts`). */
function normalizeTableRuleNode(el: LiteElementNode): void {
  const attrs = el.attributes;
  if (attrs['data-line'] === undefined && attrs['data-frame'] === undefined) return;
  if (attrs['stroke-width'] !== undefined) return;
  const thick = attrs['stroke-thickness'];
  const width = thick !== undefined ? Number(thick) * 1000 : RULE_WIDTH;
  if (!(width > 0)) return;
  if (thick !== undefined) delete attrs['stroke-thickness'];
  const dash = attrs['stroke-dasharray'];
  const cls = attrs['class'] ?? '';
  if (dash !== undefined) {
    attrs['stroke-dasharray'] = dash.split(SPLIT_WS_COMMA_RE).filter(Boolean).map((v) => Number(v) * 1000).join(',');
  }
  attrs['stroke-width'] = String(width);
  if (dash === undefined) {
    if (MJX_DASHED_RE.test(cls)) attrs['stroke-dasharray'] = String(2 * width);
    else if (MJX_DOTTED_RE.test(cls)) attrs['stroke-dasharray'] = `0,${2 * width}`;
  }
  if (MJX_DOTTED_RE.test(cls)) attrs['stroke-linecap'] = 'round';
  if (el.kind === 'rect' && attrs['fill'] === undefined) attrs['fill'] = 'none';
}

function escapeAttrValue(name: string, value: string): string {
  const s = typeof value === 'string' ? value : String(value);
  if (name === 'style' || name === 'href' || !s.includes('"')) return s;
  return s.replace(/"/g, '&quot;');
}

function escapeTextHtml(text: string): string {
  if (!text.includes('&') && !text.includes('<') && !text.includes('>')) return text;
  return text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
}

function serializeLiteNodeInto(node: LiteNode, out: string[]): void {
  if (node.kind === '#text') {
    out.push(escapeTextHtml((node as LiteTextNode).value));
    return;
  }
  if (node.kind === '#comment') {
    out.push((node as LiteTextNode).value);
    return;
  }
  const el = node as LiteElementNode;
  const attrs = el.attributes;
  let open = '<' + el.kind;
  for (const k in attrs) {
    open += ' ' + k + '="' + escapeAttrValue(k, attrs[k]!) + '"';
  }
  open += '>';
  out.push(open);
  const children = el.children;
  for (let i = 0; i < children.length; i++) serializeLiteNodeInto(children[i]!, out);
  out.push('</' + el.kind + '>');
}

export function serializeLiteChildren(el: LiteElementNode): string {
  const out: string[] = [];
  const children = el.children;
  for (let i = 0; i < children.length; i++) serializeLiteNodeInto(children[i]!, out);
  return out.join('');
}

/** Whether MathJax sized the formula's box by its container (an equation
 *  with a number: `width="100%"`) instead of in `ex`. */
export function isFullWidthSvg(svgEl: LiteElementNode): boolean {
  return PERCENT_RE.test(svgEl.attributes['width'] ?? '');
}

function collectDefs(node: LiteElementNode, defs: Map<string, string>): void {
  const children = node.children;
  for (let i = 0; i < children.length; i++) {
    const child = children[i]!;
    if (!isLiteElement(child)) continue;
    if (child.kind === 'path') {
      const id = child.attributes['id'];
      const d = child.attributes['d'];
      if (id && d) defs.set(id, d);
    } else if (child.children.length > 0) {
      collectDefs(child, defs);
    }
  }
}

/**
 * Flatten MathJax's `<svg>` `LiteElement` AST directly into paths and size it
 * in px. `exPx` is one `ex` of MathJax's sizes in px — the TeX font's x-height
 * at the formula's size.
 */
export function parseSvgElement(svgEl: LiteElementNode, exPx: number, measurePx: number | undefined): ParsedSvg | null {
  const rootAttrs = svgEl.attributes;
  const widthAttr = rootAttrs['width'];
  const heightEx = parseExValue(rootAttrs['height']) ?? 0;
  const depthPx = -(parseStyleEx(svgEl, 'vertical-align') ?? 0) * exPx;
  const heightPx = heightEx * exPx;

  let viewBox: MathViewBox;
  let widthPx: number;
  const fullWidth = PERCENT_RE.exec(widthAttr ?? '');
  if (fullWidth) {
    const minWidthPx = (parseStyleEx(svgEl, 'min-width') ?? 0) * exPx;
    const share = (Number(fullWidth[1]) / 100) * (measurePx ?? 0);
    widthPx = Math.max(minWidthPx, share);
    viewBox = { minX: 0, minY: 0, width: widthPx, height: heightPx };
  } else {
    const widthEx = parseExValue(widthAttr);
    if (widthEx === null && widthAttr !== undefined && widthAttr.trim() !== '0') return null;
    widthPx = (widthEx ?? 0) * exPx;
    const vb = rootAttrs['viewBox']?.split(/\s+/).map(Number) ?? [0, 0, 0, 0];
    viewBox = { minX: vb[0]!, minY: vb[1]!, width: vb[2]!, height: vb[3]! };
  }

  const defs = new Map<string, string>();
  const rootChildren = svgEl.children;
  for (let i = 0; i < rootChildren.length; i++) {
    const child = rootChildren[i]!;
    if (isLiteElement(child) && child.kind === 'defs') collectDefs(child, defs);
  }

  const paths: MathPath[] = [];
  const texts: string[] = [];
  const fallbackText: MathText[] = [];
  let sawMerror = false;
  let merrorTitle: string | undefined;

  const walk = (
    el: LiteElementNode,
    parentCtm: AffineMatrix,
    parentFill: string,
    parentStroke: string,
    parentStrokeWidth: number,
  ): void => {
    const name = el.kind;
    if (name === 'defs') return;
    if (name === 'line' || name === 'rect') normalizeTableRuleNode(el);
    const attrs = el.attributes;
    if (attrs['data-mml-node'] === 'merror') sawMerror = true;
    if (sawMerror && merrorTitle === undefined && attrs['title'] !== undefined) merrorTitle = attrs['title'];

    let ctm = parentCtm;
    const tr = attrs['transform'];
    if (tr) ctm = multiply(ctm, parseSvgTransform(tr));
    const fill = attrs['fill'] ?? parentFill;
    const stroke = attrs['stroke'] ?? parentStroke;
    const strokeWidth = ownStrokeWidth(attrs) ?? parentStrokeWidth;

    if (name === 'g') {
      const ch = el.children;
      for (let i = 0; i < ch.length; i++) {
        const child = ch[i]!;
        if (isLiteElement(child)) walk(child, ctm, fill, stroke, strokeWidth);
      }
      return;
    }
    if (name === 'use') {
      const ref = attrs['xlink:href'] ?? attrs['href'] ?? '';
      const id = ref.startsWith('#') ? ref.slice(1) : ref;
      const dRaw = defs.get(id);
      if (dRaw) paths.push({ d: transformPath(dRaw, ctm), fill });
      return;
    }
    if (name === 'svg') {
      const x = viewportLength(attrs['x'], viewBox.width) ?? 0;
      const y = viewportLength(attrs['y'], viewBox.height) ?? 0;
      const w = viewportLength(attrs['width'], viewBox.width) ?? viewBox.width;
      const h = viewportLength(attrs['height'], viewBox.height) ?? viewBox.height;
      const vb = attrs['viewBox']?.trim().split(SPLIT_WS_COMMA_RE).map(Number);
      ctm = multiply(ctm, vb && vb.length === 4 && vb.every(Number.isFinite)
        ? viewportMatrix(vb, x, y, w, h, attrs['preserveAspectRatio'])
        : [1, 0, 0, 1, x, y]);
      const ch = el.children;
      for (let i = 0; i < ch.length; i++) {
        const child = ch[i]!;
        if (isLiteElement(child)) walk(child, ctm, fill, stroke, strokeWidth);
      }
      return;
    }
    if (name === 'text') {
      const content = serializeLiteChildren(el);
      // MathJax emits individual text characters at the local origin.
      // Keep the unescaped data, including the scale of a script or tag.
      const text = el.children.map(c => !isLiteElement(c) && c.kind === '#text' ? c.value : '').join('');
      const size = Number.parseFloat(attrs['font-size'] ?? '1000');
      const em = size * Math.hypot(ctm[2], ctm[3]);
      if (text && Number.isFinite(em) && em > 0) {
        fallbackText.push({ text, x: ctm[4], y: ctm[5], em, fill, beforePath: paths.length });
      }
      let kept = '';
      for (const k in attrs) {
        if (k !== 'transform' && k !== 'fill') kept += ` ${k}="${escapeAttrValue(k, attrs[k]!)}"`;
      }
      const matrix = `${+ctm[0].toFixed(4)} ${+ctm[1].toFixed(4)} ${+ctm[2].toFixed(4)} ${+ctm[3].toFixed(4)} ${+ctm[4].toFixed(4)} ${+ctm[5].toFixed(4)}`;
      texts.push(`<text transform="matrix(${matrix})" fill="${fill}"${kept}>${content}</text>`);
      return;
    }
    if (name === 'path' || name === 'rect' || name === 'line' || name === 'ellipse' || name === 'circle') {
      for (const o of shapeOutlines(name, attrs, fill, stroke, strokeWidth)) {
        paths.push({ d: transformPath(o.d, ctm), fill: o.fill });
      }
      return;
    }
    const ch = el.children;
    for (let i = 0; i < ch.length; i++) {
      const child = ch[i]!;
      if (isLiteElement(child)) walk(child, parentCtm, parentFill, parentStroke, parentStrokeWidth);
    }
  };

  for (let i = 0; i < rootChildren.length; i++) {
    const child = rootChildren[i]!;
    if (isLiteElement(child) && child.kind !== 'defs') {
      walk(child, IDENTITY, 'currentColor', 'currentColor', 1);
    }
  }

  const error = merrorTitle ?? (sawMerror ? 'Invalid LaTeX' : undefined);
  return { viewBox, widthPx, heightPx, depthPx, paths, texts, ...(fallbackText.length ? { fallbackText } : {}), ...(error ? { error } : {}) };
}
