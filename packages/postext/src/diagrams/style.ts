// The paint style a diagram is drawn with (#1958): its theme chain, the
// book's `diagrams` keys and the per-type overrides laid over each other,
// colours read against the book, lengths in px.
import type { ColorValue, Dimension } from '../types.js';
import type { DiagramClassConfig, DiagramStyleLayer, DiagramThemeConfig, ResolvedDiagramsConfig } from '../types/resources/diagrams.js';
import { dimensionToPx } from '../units.js';
import { BUILTIN_THEMES, MERMAID_THEME_NAMES, type ThemeClass, type ThemeLayer, type ThemeSpec } from './themes.js';
import { singleInkHex } from '../svg/singleInk.js';

export interface BoxPaint {
  fill: string | null;
  stroke: string;
  strokeWidth: number;
  text: string;
  dash: boolean;
}

export interface DiagramPaintStyle {
  font: { family: string; size: number; labelSize: number; titleSize: number; weight: number; titleWeight: number };
  text: string;
  background: string | null;
  node: BoxPaint & { radius: number; padX: number; padY: number; maxWidth: number; shadow: boolean };
  edge: { color: string; width: number; routing: 'orthogonal' | 'spline' | 'straight'; cornerRadius: number; arrowHead: 'filled' | 'open' | 'line'; capSize: number; labelBackground: string | null; text: string };
  group: BoxPaint & { padding: number; radius: number; titleAlign: 'left' | 'center' };
  note: BoxPaint;
  spacing: { node: number; rank: number };
  palette: string[];
  sketch: boolean;
  grid: { color: string; step: number } | null;
  classes: Record<string, { node?: Partial<BoxPaint> & { fontWeight?: number }; edge?: { color?: string; width?: number; dash?: boolean } }>;
  sourceStyles: 'classes' | 'ignore' | 'honour';
  /** The theme the diagram was drawn in. */
  theme: string;
}

/** What the style reads from the book. */
export interface DiagramBook {
  dpi: number;
  bodyFamily: string;
  bodySizePx: number;
  monoFamily: string;
  textHex: string;
  inkHex: string;
  /** Recolour everything to tints of this ink (`diagramStyle.singleInk`). */
  singleInk?: string | null;
}

const hexOf = (c: ColorValue | 'none' | undefined): string | undefined => (c === undefined ? undefined : c === 'none' ? 'none' : c.hex);

/** A config layer (colours as `ColorValue`) as a theme layer. */
export function layerFromConfig(l: DiagramStyleLayer | undefined): ThemeLayer {
  if (!l) return {};
  const out: ThemeLayer = {};
  if (l.font) out.font = { ...l.font };
  if (l.node) out.node = { ...l.node, fill: hexOf(l.node.fill), stroke: hexOf(l.node.stroke), textColor: hexOf(l.node.textColor) };
  if (l.edge) out.edge = { ...l.edge, color: hexOf(l.edge.color), labelBackground: hexOf(l.edge.labelBackground), textColor: hexOf(l.edge.textColor) };
  if (l.group) out.group = { ...l.group, fill: hexOf(l.group.fill), stroke: hexOf(l.group.stroke), textColor: hexOf(l.group.textColor) };
  if (l.note) out.note = { fill: hexOf(l.note.fill), stroke: hexOf(l.note.stroke), textColor: hexOf(l.note.textColor) };
  if (l.spacing) out.spacing = { ...l.spacing };
  if (l.textColor) out.textColor = l.textColor.hex;
  if (l.background) out.background = hexOf(l.background);
  if (l.palette) out.palette = l.palette.map((c) => c.hex);
  return out;
}

function classesFromConfig(list: readonly DiagramClassConfig[] | undefined): Record<string, ThemeClass> {
  const out: Record<string, ThemeClass> = {};
  // A list only (#2427): an object map is reported by the config checks.
  for (const c of Array.isArray(list) ? list : []) {
    if (!c || typeof c !== 'object' || typeof c.id !== 'string') continue;
    out[c.id] = {
      ...(c.node ? { node: { ...c.node, fill: c.node.fill === undefined ? undefined : c.node.fill === 'none' ? 'none' : c.node.fill.hex, stroke: c.node.stroke?.hex, textColor: c.node.textColor?.hex } } : {}),
      ...(c.edge ? { edge: { ...c.edge, color: c.edge.color?.hex } } : {}),
    };
  }
  return out;
}

/** A user theme (`diagramThemes`) as a theme spec. */
export function themeFromConfig(t: DiagramThemeConfig): ThemeSpec {
  const types: Partial<Record<string, ThemeLayer>> = {};
  for (const [k, v] of Object.entries(t.types ?? {})) types[k] = layerFromConfig(v);
  return {
    ...layerFromConfig(t),
    id: t.id,
    name: t.name ?? t.id,
    extends: t.extends ?? 'book',
    ...(t.sketch !== undefined ? { sketch: t.sketch } : {}),
    ...(t.grid ? { grid: { ...(t.grid.color ? { color: t.grid.color.hex } : {}), ...(t.grid.step ? { step: t.grid.step } : {}) } } : {}),
    ...(t.classes ? { classes: classesFromConfig(t.classes) } : {}),
    ...(t.types ? { types } : {}),
    ...(t.sourceStyles ? { sourceStyles: t.sourceStyles } : {}),
  };
}

const defined = <T extends object>(o: T | undefined): Partial<T> => {
  const out: Record<string, unknown> = {};
  for (const [k, v] of Object.entries(o ?? {})) if (v !== undefined) out[k] = v;
  return out as Partial<T>;
};

/** `over` laid on `under`, key group by key group. */
export function layLayer(under: ThemeLayer, over: ThemeLayer | undefined): ThemeLayer {
  if (!over) return under;
  return {
    font: { ...under.font, ...defined(over.font) },
    node: { ...under.node, ...defined(over.node) },
    edge: { ...under.edge, ...defined(over.edge) },
    group: { ...under.group, ...defined(over.group) },
    note: { ...under.note, ...defined(over.note) },
    spacing: { ...under.spacing, ...defined(over.spacing) },
    textColor: over.textColor ?? under.textColor,
    background: over.background ?? under.background,
    palette: over.palette && over.palette.length > 0 ? over.palette : under.palette,
  } as ThemeLayer;
}

/** Every theme the book knows: the built-ins and its own. */
export function allThemes(resolved: Pick<ResolvedDiagramsConfig, 'themes'>): ThemeSpec[] {
  const own = resolved.themes.map(themeFromConfig);
  return [...BUILTIN_THEMES.filter((b) => !own.some((o) => o.id === b.id)), ...own];
}

/** The theme `id` names, its chain flattened (built-in `book` at the root). */
export function flattenTheme(id: string, themes: readonly ThemeSpec[]): { layer: ThemeLayer; spec: ThemeSpec; classes: Record<string, ThemeClass>; types: Partial<Record<string, ThemeLayer>>; found: boolean } {
  const chain: ThemeSpec[] = [];
  let cur = themes.find((t) => t.id === id);
  const found = cur !== undefined;
  if (!cur) cur = themes.find((t) => t.id === 'book')!;
  for (let k = 0; cur && k < 16; k++) {
    chain.unshift(cur);
    if (!cur.extends || cur.extends === cur.id) break;
    const next = themes.find((t) => t.id === cur!.extends);
    if (!next) break;
    cur = next;
  }
  if (chain[0]!.id !== 'book') chain.unshift(themes.find((t) => t.id === 'book')!);
  let layer: ThemeLayer = {};
  let classes: Record<string, ThemeClass> = {};
  const types: Partial<Record<string, ThemeLayer>> = {};
  const spec: ThemeSpec = { id: chain[chain.length - 1]!.id, name: chain[chain.length - 1]!.name };
  for (const t of chain) {
    layer = layLayer(layer, t);
    classes = { ...classes, ...(t.classes ?? {}) };
    for (const [k, v] of Object.entries(t.types ?? {})) types[k] = layLayer(types[k] ?? {}, v);
    if (t.sketch !== undefined) spec.sketch = t.sketch;
    if (t.grid !== undefined) spec.grid = t.grid;
    if (t.sourceStyles !== undefined) spec.sourceStyles = t.sourceStyles;
  }
  return { layer, spec, classes, types, found };
}

/** Read a theme colour against the book. */
export function bookColor(c: string | undefined, book: DiagramBook, fallback: string): string {
  const v = c ?? fallback;
  let hex: string;
  if (v === '@text') hex = book.textHex;
  else if (v === '@paper') hex = '#ffffff';
  else if (v === '@ink') hex = book.inkHex;
  else if (v.startsWith('@ink:')) hex = tintHex(book.inkHex, Number(v.slice(5)) / 100);
  else hex = v;
  return book.singleInk && hex !== 'none' ? singleInkHex(hex, book.singleInk) : hex;
}

/** `ink` laid over paper at `share` (0–1). */
export function tintHex(ink: string, share: number): string {
  const m = /^#?([0-9a-f]{6})$/i.exec(ink.trim());
  if (!m) return ink;
  const n = parseInt(m[1]!, 16);
  const ch = (shift: number) => Math.round(255 - (255 - ((n >> shift) & 255)) * Math.max(0, Math.min(1, share)));
  return `#${[16, 8, 0].map((s) => ch(s).toString(16).padStart(2, '0')).join('')}`;
}

const fillOf = (c: string | undefined, book: DiagramBook, fallback: string): string | null => {
  const v = bookColor(c, book, fallback);
  return v === 'none' ? null : v;
};

/**
 * The paint style of a diagram of `kind` in theme `themeId` (else the
 * book's `diagrams.theme`), with the book's `diagrams` keys over it when it
 * is the book's theme, and the per-type layers over both.
 */
export function diagramPaintStyle(resolved: ResolvedDiagramsConfig, book: DiagramBook, kind: string, themeId?: string): DiagramPaintStyle {
  const id = themeId ? (MERMAID_THEME_NAMES[themeId] ?? themeId) : resolved.theme;
  const themes = allThemes(resolved);
  const flat = flattenTheme(id, themes);
  const own = !themeId || id === resolved.theme;
  let layer = flat.layer;
  if (own) layer = layLayer(layer, layerFromConfig(resolved.layer));
  layer = layLayer(layer, flat.types[kind]);
  if (own) layer = layLayer(layer, layerFromConfig(resolved.types[kind as keyof typeof resolved.types]));
  const classes: Record<string, ThemeClass> = { ...flat.classes, ...(own ? classesFromConfig(resolved.classes) : {}) };

  const f = layer.font ?? {};
  const family = f.family === undefined || f.family === 'body' ? book.bodyFamily : f.family === 'mono' ? book.monoFamily : f.family;
  const size = len(f.size, book, book.bodySizePx * 0.85, book.bodySizePx);
  const at = (d: Dimension | undefined, fallback: number, base = size) => len(d, book, fallback, base);
  const n = layer.node ?? {};
  const e = layer.edge ?? {};
  const g = layer.group ?? {};
  const no = layer.note ?? {};
  const text = bookColor(layer.textColor, book, '@text');
  const style: DiagramPaintStyle = {
    font: {
      family,
      size,
      labelSize: at(f.labelSize, size * 0.88),
      titleSize: at(f.titleSize, size * 1.08),
      weight: f.weight ?? 400,
      titleWeight: f.titleWeight ?? 600,
    },
    text,
    background: fillOf(layer.background, book, 'none'),
    node: {
      fill: fillOf(n.fill, book, '@paper'),
      stroke: bookColor(n.stroke, book, '@text'),
      strokeWidth: at(n.strokeWidth, 0.8),
      text: bookColor(n.textColor, book, text),
      dash: n.dash ?? false,
      radius: at(n.radius, 3),
      padX: at(n.paddingX, size * 0.85),
      padY: at(n.paddingY, size * 0.5),
      maxWidth: at(n.maxWidth, size * 12),
      shadow: n.shadow ?? false,
    },
    edge: {
      color: bookColor(e.color, book, '@text'),
      width: at(e.width, 0.8),
      routing: e.routing ?? 'orthogonal',
      cornerRadius: at(e.cornerRadius, 4),
      arrowHead: e.arrowHead ?? 'filled',
      capSize: at(e.capSize, size * 0.5),
      labelBackground: fillOf(e.labelBackground, book, '@paper'),
      text: bookColor(e.textColor, book, text),
    },
    group: {
      fill: fillOf(g.fill, book, 'none'),
      stroke: bookColor(g.stroke, book, '#999999'),
      strokeWidth: at(g.strokeWidth, 0.6),
      text: bookColor(g.textColor, book, text),
      dash: g.dash ?? false,
      padding: at(g.padding, size * 0.8),
      radius: at(g.radius, 2),
      titleAlign: g.titleAlign ?? 'left',
    },
    note: {
      fill: fillOf(no.fill, book, '#f1efe8'),
      stroke: bookColor(no.stroke, book, '#999999'),
      strokeWidth: at(n.strokeWidth, 0.8),
      text: bookColor(no.textColor, book, text),
      dash: false,
    },
    spacing: { node: at(layer.spacing?.node, size * 1.8), rank: at(layer.spacing?.rank, size * 2.6) },
    palette: (layer.palette ?? ['@text']).map((c) => bookColor(c, book, '@text')),
    sketch: flat.spec.sketch ?? false,
    grid: flat.spec.grid ? { color: bookColor(flat.spec.grid.color, book, '#cccccc'), step: at(flat.spec.grid.step, 8) } : null,
    classes: {},
    sourceStyles: resolved.sourceStyles ?? flat.spec.sourceStyles ?? 'classes',
    theme: flat.found ? id : resolved.theme,
  };
  for (const [name, c] of Object.entries(classes)) {
    style.classes[name] = {
      ...(c.node ? {
        node: {
          ...(c.node.fill !== undefined ? { fill: fillOf(c.node.fill, book, 'none') } : {}),
          ...(c.node.stroke !== undefined ? { stroke: bookColor(c.node.stroke, book, '@text') } : {}),
          ...(c.node.strokeWidth !== undefined ? { strokeWidth: at(c.node.strokeWidth, 1) } : {}),
          ...(c.node.textColor !== undefined ? { text: bookColor(c.node.textColor, book, text) } : {}),
          ...(c.node.dash !== undefined ? { dash: c.node.dash } : {}),
          ...(c.node.fontWeight !== undefined ? { fontWeight: c.node.fontWeight } : {}),
        },
      } : {}),
      ...(c.edge ? {
        edge: {
          ...(c.edge.color !== undefined ? { color: bookColor(c.edge.color, book, '@text') } : {}),
          ...(c.edge.width !== undefined ? { width: at(c.edge.width, 1) } : {}),
          ...(c.edge.dash !== undefined ? { dash: c.edge.dash } : {}),
        },
      } : {}),
    };
  }
  return style;
}

function len(d: Dimension | undefined, book: DiagramBook, fallback: number, base: number): number {
  if (!d) return fallback;
  const v = dimensionToPx(d, book.dpi, base);
  return Number.isFinite(v) && v >= 0 ? v : fallback;
}
