// Draw a diagram written as code (#1958): read its source, pick its style,
// lay it out and paint it. Synchronous and memoised: the same source in
// the same style at the same width is drawn once per font generation.
import type { ResolvedDiagramsConfig } from '../types/resources/diagrams.js';
import type { DiagramModel, ParsedDiagram } from './model.js';
import type { DiagramNodeBox, DiagramNudge, DiagramRender, DiagramWarning } from './types.js';
import { parseDiagram, type DiagramFormat } from './parse.js';
import { diagramPaintStyle, type DiagramBook, type DiagramPaintStyle } from './style.js';
import { MERMAID_THEME_NAMES } from './themes.js';
import { measureWith, type Measure } from './text.js';
import { paintGraph, type PaintContext } from './paint/graph.js';
import { paintSequence } from './paint/sequence.js';
import { paintPie, paintQuadrant, paintXyChart } from './paint/charts.js';
import { paintGantt } from './paint/gantt.js';
import { paintTimeline } from './paint/timeline.js';
import { paintMindmap } from './paint/mindmap.js';
import { paintGitGraph } from './paint/gitgraph.js';
import { paintJourney } from './paint/journey.js';
import { describeDiagram } from './alt.js';
import { measurementGeneration } from '../measure/canvas.js';
import { thickenStrokes } from './paint/drawing.js';
import { dimensionToPx } from '../units.js';

export type { DiagramFormat } from './parse.js';

export interface DiagramRenderOptions {
  diagrams: ResolvedDiagramsConfig;
  book: DiagramBook;
  /** A theme the fence or resource picks (`theme=…`). */
  theme?: string;
  /** The column the diagram is set in, px: charts are drawn at it. */
  width: number;
  /** The document's language, for numbers and made alt text. */
  lang?: string;
  measure?: Measure;
  /** Layout hints (#1972): graph nodes moved by hand, in em of the node
   *  labels, by node id. */
  nudge?: Readonly<Record<string, DiagramNudge>>;
}

const cache = new Map<string, DiagramRender>();
const MAX_CACHE = 400;

export function clearDiagramCache(): void {
  cache.clear();
}

/** Mermaid's theme variables, as the paint style's keys. */
function applyThemeVariables(style: DiagramPaintStyle, vars: Record<string, string>): void {
  const v = (k: string) => vars[k];
  if (v('primaryColor')) style.node.fill = v('primaryColor')!;
  if (v('primaryBorderColor')) style.node.stroke = v('primaryBorderColor')!;
  if (v('primaryTextColor')) { style.node.text = v('primaryTextColor')!; style.text = v('primaryTextColor')!; }
  if (v('lineColor')) style.edge.color = v('lineColor')!;
  if (v('textColor')) { style.edge.text = v('textColor')!; style.text = v('textColor')!; }
  if (v('clusterBkg') ?? v('secondaryColor')) style.group.fill = (v('clusterBkg') ?? v('secondaryColor'))!;
  if (v('clusterBorder')) style.group.stroke = v('clusterBorder')!;
  if (v('noteBkgColor')) style.note.fill = v('noteBkgColor')!;
  if (v('noteBorderColor')) style.note.stroke = v('noteBorderColor')!;
  if (v('edgeLabelBackground')) style.edge.labelBackground = v('edgeLabelBackground')!;
  if (v('background')) style.background = v('background')!;
  if (v('fontFamily')) style.font.family = v('fontFamily')!.split(',')[0]!.replace(/["']/g, '').trim();
  const pie = Object.keys(vars).filter((k) => /^pie\d+$/.test(k)).sort((a, b) => Number(a.slice(3)) - Number(b.slice(3)));
  if (pie.length) style.palette = pie.map((k) => vars[k]!);
}

/** The model's kind as `diagrams.types` names it. */
const typeKey = (m: DiagramModel): string => m.kind;

export function renderDiagram(source: string, format: DiagramFormat, opts: DiagramRenderOptions): DiagramRender {
  const key = [format, source, opts.theme ?? '', Math.round(opts.width), opts.lang ?? '', measurementGeneration(), JSON.stringify(opts.diagrams), JSON.stringify(opts.book), opts.measure ? 'm' : '', opts.nudge ? JSON.stringify(opts.nudge) : ''].join('\u0000');
  const hit = cache.get(key);
  if (hit) return hit;
  const out = draw(source, format, opts);
  if (cache.size >= MAX_CACHE) cache.delete(cache.keys().next().value!);
  cache.set(key, out);
  return out;
}

function draw(source: string, format: DiagramFormat, opts: DiagramRenderOptions): DiagramRender {
  const warnings: DiagramWarning[] = [];
  const parsed = parseDiagram(source, format);
  if (!parsed.ok) {
    warnings.push(parsed.error === 'unsupported'
      ? { kind: 'diagramTypeUnsupported', ...(parsed.type ? { name: parsed.type } : {}), ...(parsed.line ? { line: parsed.line } : {}) }
      : { kind: 'diagramSyntaxError', ...(parsed.type ? { name: parsed.type } : {}), ...(parsed.line ? { line: parsed.line } : {}) });
    return { drawing: { widthPx: 0, heightPx: 0, items: [], svg: '', textFont: opts.book.bodyFamily }, alt: '', warnings, failed: true, minStroke: 0, minText: 0 };
  }
  const d: ParsedDiagram = parsed.diagram;
  for (const s of d.skipped.slice(0, 8)) warnings.push({ kind: 'diagramSyntaxError', line: s.line, text: s.text.slice(0, 80) });
  // A Mermaid theme named in the source is honoured under the Mermaid
  // looks; elsewhere the book's theme stands.
  let theme = opts.theme;
  const current = theme ? (MERMAID_THEME_NAMES[theme] ?? theme) : opts.diagrams.theme;
  const mermaidLook = current.startsWith('mermaid-');
  if (d.init?.theme && MERMAID_THEME_NAMES[d.init.theme]) {
    if (mermaidLook) theme = MERMAID_THEME_NAMES[d.init.theme];
    else warnings.push({ kind: 'diagramStyleIgnored', name: `theme ${d.init.theme}` });
  }
  if (opts.theme && !MERMAID_THEME_NAMES[opts.theme] && opts.theme !== opts.diagrams.theme && !isKnownTheme(opts.theme, opts.diagrams)) {
    warnings.push({ kind: 'diagramUnknownTheme', name: opts.theme });
  }
  const style = diagramPaintStyle(opts.diagrams, opts.book, typeKey(d.model), theme);
  if (d.init?.themeVariables && Object.keys(d.init.themeVariables).length) {
    if (style.sourceStyles === 'honour') applyThemeVariables(style, d.init.themeVariables);
    else if (style.sourceStyles === 'classes') warnings.push({ kind: 'diagramStyleIgnored', name: 'themeVariables' });
  }
  // Look attributes the source sets (Graphviz `fontname`, PlantUML
  // `skinparam` …) give way to the book's style.
  if (style.sourceStyles !== 'ignore') for (const name of d.ignoredStyles ?? []) warnings.push({ kind: 'diagramStyleIgnored', name });
  const ctx: PaintContext = { style, measure: opts.measure ?? measureWith, classDefs: d.classDefs, warnings, ...(opts.nudge ? { nudge: opts.nudge } : {}) };
  const chartCtx = { ...ctx, width: Math.max(120, opts.width), ...(opts.lang ? { lang: opts.lang } : {}) };
  let out;
  let nodes: DiagramNodeBox[] | undefined;
  let steps: number | undefined;
  switch (d.model.kind) {
    case 'flowchart':
    case 'state':
    case 'class':
    case 'er':
      out = paintGraph(d.model, ctx, d.title);
      nodes = out.nodes;
      break;
    case 'sequence':
      out = paintSequence(d.model, ctx, d.title);
      steps = out.steps;
      break;
    case 'pie':
      out = paintPie(d.model, chartCtx);
      break;
    case 'xychart':
      out = paintXyChart(d.model, chartCtx);
      break;
    case 'quadrant':
      out = paintQuadrant(d.model, chartCtx);
      break;
    case 'gantt':
      out = paintGantt(d.model, chartCtx, d.title);
      break;
    case 'timeline':
      out = paintTimeline(d.model, chartCtx, d.title);
      break;
    case 'mindmap':
      out = paintMindmap(d.model, chartCtx, d.title);
      break;
    case 'gitgraph':
      out = paintGitGraph(d.model, chartCtx, d.title);
      break;
    case 'journey':
      out = paintJourney(d.model, chartCtx, d.title);
      break;
  }
  // Hints on a diagram that is not a graph name nothing it draws.
  if (opts.nudge && !nodes) for (const id of Object.keys(opts.nudge)) warnings.push({ kind: 'diagramStaleHint', name: id });
  const made = describeDiagram(d.model, opts.lang, d.title);
  const alt = [d.accTitle, d.accDescr].filter(Boolean).join('. ') || made.alt;
  const description = made.description;
  let drawing = out.drawing.toSystem(out.width, out.height, d.accTitle ?? alt, description || undefined);
  // Scaled down to its column, a stroke still prints (#2429): one that the
  // scale would take under `print.minStrokeWidth` is drawn that thick as set.
  const { fit, print } = opts.diagrams;
  if (print.thickenStrokes !== false && fit === 'column' && out.width > opts.width && opts.width > 0) {
    const floor = dimensionToPx(print.minStrokeWidth, opts.book.dpi) / (opts.width / out.width);
    if (floor > 0 && Number.isFinite(floor)) drawing = thickenStrokes(drawing, floor);
  }
  let minStroke = Infinity;
  let minText = Infinity;
  for (const it of drawing.items) {
    if (it.type === 'path' && !it.fill && it.strokeWidth !== undefined) minStroke = Math.min(minStroke, it.strokeWidth);
    if (it.type === 'text') minText = Math.min(minText, it.sizePx);
  }
  return {
    drawing, kind: d.model.kind, alt, ...(description ? { description } : {}), warnings,
    minStroke: Number.isFinite(minStroke) ? minStroke : 0,
    minText: Number.isFinite(minText) ? minText : 0,
    ...(nodes && nodes.length > 0 ? { nodes, em: style.font.size } : {}),
    ...(steps ? { steps } : {}),
  };
}

function isKnownTheme(id: string, diagrams: ResolvedDiagramsConfig): boolean {
  return diagrams.themes.some((t) => t.id === id) || ['book', 'classic', 'ink', 'blueprint', 'sketch', 'mermaid-default', 'mermaid-neutral', 'mermaid-dark', 'mermaid-forest', 'mermaid-base'].includes(id);
}
