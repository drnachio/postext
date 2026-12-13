// One diagram drawn by itself (#2033): what `postext diagram` and any host
// that shows a single diagram need, without laying a book out. The drawing,
// scale and warnings are the ones the book's layout gives the same diagram
// in its column, size checks included.
import type { Dimension, PostextConfig, Resource } from '../../types.js';
import type { ResolvedConfig } from '../../vdt.js';
import type { DiagramProblem } from '../../vdt/contentWarnings/layout.js';
import type { DiagramFormat } from '../../diagrams/parse.js';
import type { DiagramNudge, DiagramRender } from '../../diagrams/types.js';
import type { Measure } from '../../diagrams/text.js';
import type { ResolvedDiagramsConfig } from '../../types/resources/diagrams.js';
import { dimensionToPx } from '../../units.js';
import { renderDiagram } from '../../diagrams/render.js';
import { diagramsOf } from '../../defaults/resources/diagrams.js';
import { resolveAllConfig, resolvedLocale, computeColumnBboxes } from '../config.js';
import { computePageMetrics } from '../blocks/buildHelpers.js';
import { widthShareIn } from '../floats/placementLength.js';
import { diagramBookOf, DIAGRAM_PROBLEM_OF } from './diagramResources.js';
import { parseMarkdownMemo } from '../../parse/index.js';
import { extractFrontmatter } from '../../parse/frontmatter.js';
import { readNudgeAttr, readWidthAttr } from '../../parse/diagramFence.js';
import { codeParseOptions } from '../code/codeBlocks.js';
import { layoutResourceBlock } from './resourceLayout/resourceBlock.js';
import { effectiveResourceTypes } from '../../defaults/resources/resourceTypes.js';
import { UNNUMBERED_RESOURCE_TYPE_ID } from '../../defaults/resources/resourceTypes.js';

/** The slot a diagram is drawn for: one text column, the text block
 *  (`size=page`), a share of the column (0 < w < 1) or a length. */
export type DiagramWidthContext = 'column' | 'page' | number | Dimension;

/** A problem with one diagram, as the `diagram` content warning has it. */
export interface DiagramProblemReport {
  problem: DiagramProblem;
  name?: string;
  line?: number;
  text?: string;
  scale?: number;
  sizePt?: number;
}

export interface StandaloneDiagramInput {
  source: string;
  format: DiagramFormat;
  /** The fence's or resource's own theme, nudge, alt text and width. */
  theme?: string;
  nudge?: Readonly<Record<string, DiagramNudge>>;
  altText?: string;
  /** `size=page`: the diagram spans the text block. */
  span?: 'page';
  /** `width=…`: a share of its slot or a length. */
  width?: number | Dimension;
  /** Its caption: a captioned figure fits the page with it. */
  caption?: string;
}

export interface StandaloneDiagramOptions {
  /** The slot to draw for; default the input's own (`span`, `width`),
   *  else one column. */
  width?: DiagramWidthContext;
  /** Overrides `diagrams.fit`. */
  fit?: 'column' | 'natural';
  /** Overrides the input's theme. */
  theme?: string;
  /** Layout hints tried over the input's own (by node id). */
  nudge?: Readonly<Record<string, DiagramNudge>>;
  measure?: Measure;
}

export interface StandaloneDiagram {
  render: DiagramRender;
  /** What the width was taken from. */
  context: 'column' | 'page' | 'share' | 'length';
  /** One text column and the slot drawn for, px at the page's dpi. */
  columnPx: number;
  slotPx: number;
  dpi: number;
  /** The ink of its words and lines (what `currentColor` stands for in
   *  its SVG) and the book's paper colour. */
  ink: string;
  paper: string;
  /** The scale it is set at in the slot, and its size as set, px. */
  scale: number;
  widthPx: number;
  heightPx: number;
  /** The thinnest stroke and smallest word as set, px. */
  minStrokePx: number;
  minTextPx: number;
  alt: string;
  theme: string;
  nudge?: Readonly<Record<string, DiagramNudge>>;
  /** Every problem, size checks included: the ones `postext check` gives
   *  the same diagram in a laid-out book. */
  problems: DiagramProblemReport[];
  failed: boolean;
}

const round = (v: number, k = 100) => Math.round(v * k) / k;

/** The size problems of a diagram as set (#1958): under `diagrams.minScale`,
 *  strokes under `print.minStrokeWidth`, words under `print.minTextSize`.
 *  Shared by the laid-out book's warnings and the standalone drawing. */
export function diagramSizeProblems(
  set: { scale: number; minStrokePx: number; minTextPx: number },
  diagrams: ResolvedDiagramsConfig,
  dpi: number,
): DiagramProblemReport[] {
  const out: DiagramProblemReport[] = [];
  const pt = (px: number) => (px * 72) / dpi;
  const minStroke = dimensionToPx(diagrams.print.minStrokeWidth, dpi);
  const minText = dimensionToPx(diagrams.print.minTextSize, dpi);
  if (set.scale < diagrams.minScale) out.push({ problem: 'scaled', scale: round(set.scale) });
  if (set.minStrokePx > 0 && set.minStrokePx < minStroke - 1e-6) out.push({ problem: 'hairline', sizePt: round(pt(set.minStrokePx)) });
  if (set.minTextPx > 0 && set.minTextPx < minText - 1e-6) out.push({ problem: 'textTooSmall', sizePt: round(pt(set.minTextPx), 10) });
  return out;
}

/** The width of one text column and of the text block under `resolved`, px. */
export function diagramSlotsOf(resolved: ResolvedConfig): { columnPx: number; pagePx: number } {
  const metrics = computePageMetrics(resolved);
  const pagePx = metrics.contentArea.width;
  const columnPx = computeColumnBboxes(metrics.contentArea, resolved)[0]?.width ?? pagePx;
  return { columnPx, pagePx };
}

/**
 * Draw one diagram as the book would set it (#2033): resolve `config`, pick
 * the slot (a column, the text block, a share or a length), draw it with
 * the book's faces, ink, `diagrams` and themes, fit it to the slot as
 * `diagrams.fit` says, and report every problem, the size checks a laid-out
 * book makes included. Pure and synchronous, like `renderDiagram`.
 */
export function renderDiagramFor(
  input: StandaloneDiagramInput,
  config: PostextConfig | undefined,
  opts: StandaloneDiagramOptions = {},
): StandaloneDiagram {
  const resolved = resolveAllConfig(config);
  const dpi = resolved.page.dpi;
  const diagrams = diagramsOf(resolved);
  const { columnPx, pagePx } = diagramSlotsOf(resolved);
  const want: DiagramWidthContext = opts.width ?? (input.span === 'page' ? 'page' : 'column');
  const base = want === 'page' ? pagePx : columnPx;
  let context: StandaloneDiagram['context'] = want === 'page' ? 'page' : 'column';
  let slotPx = base;
  const share = typeof want === 'number' || typeof want === 'object' ? want : input.width;
  if (share !== undefined) {
    const k = widthShareIn(share, base, dpi);
    if (k < 1) slotPx = base * k;
    else if (typeof share === 'object' && (share.unit === 'px' || share.unit === 'em' || share.unit === 'rem')) slotPx = dimensionToPx(share, dpi);
    if (typeof want === 'number' || typeof want === 'object') context = typeof want === 'number' ? 'share' : 'length';
  }
  const theme = opts.theme ?? input.theme;
  const nudge = opts.nudge || input.nudge ? { ...(input.nudge ?? {}), ...(opts.nudge ?? {}) } : undefined;
  const render = renderDiagram(input.source, input.format, {
    diagrams,
    book: diagramBookOf(resolved),
    ...(theme ? { theme } : {}),
    width: Math.max(40, slotPx),
    lang: resolvedLocale(resolved),
    ...(opts.measure ? { measure: opts.measure } : {}),
    ...(nudge && Object.keys(nudge).length > 0 ? { nudge } : {}),
  });
  const problems: DiagramProblemReport[] = render.warnings.map((w) => ({
    problem: (DIAGRAM_PROBLEM_OF[w.kind] ?? w.kind) as DiagramProblem,
    ...(w.name ? { name: w.name } : {}),
    ...(w.line ? { line: w.line } : {}),
    ...(w.text ? { text: w.text } : {}),
  }));
  const natural = render.drawing.widthPx;
  const naturalH = render.drawing.heightPx;
  const failed = !!render.failed || !(natural > 0) || !(naturalH > 0);
  const fit = opts.fit ?? diagrams.fit;
  // Set as the book sets a figure: scaled to its slot, then, fitted to its
  // column, to the height of the page with its caption.
  const set = failed
    ? { scale: 1, widthPx: 0, heightPx: 0, minStrokePx: 0, minTextPx: 0 }
    : setAsFigure(input, config, fit === diagrams.fit ? resolved : { ...resolved, diagrams: { ...diagrams, fit } }, slotPx, theme, nudge)
      ?? { scale: fit === 'column' && natural > slotPx ? slotPx / natural : 1, widthPx: 0, heightPx: 0, minStrokePx: 0, minTextPx: 0 };
  if (!failed && set.widthPx === 0) {
    set.widthPx = natural * set.scale;
    set.heightPx = naturalH * set.scale;
    set.minStrokePx = render.minStroke * set.scale;
    set.minTextPx = render.minText * set.scale;
  }
  if (!failed) problems.push(...diagramSizeProblems(set, { ...diagrams, fit }, dpi));
  return {
    render,
    context,
    columnPx,
    slotPx,
    dpi,
    ink: diagramBookOf(resolved).textHex,
    // A page with no colour of its own prints on white paper.
    paper: resolved.page.backgroundColor.hex === 'transparent' ? '#ffffff' : resolved.page.backgroundColor.hex,
    scale: set.scale,
    widthPx: set.widthPx,
    heightPx: set.heightPx,
    minStrokePx: set.minStrokePx,
    minTextPx: set.minTextPx,
    alt: input.altText?.trim() || render.alt,
    theme: theme ?? diagrams.theme,
    ...(nudge && Object.keys(nudge).length > 0 ? { nudge } : {}),
    problems,
    failed,
  };
}


/** The diagram laid out as the book lays out a figure in a slot
 *  `slotPx` wide: its scale, its size as set and its thinnest stroke and
 *  smallest word. Undefined when the figure cannot be laid out here. */
function setAsFigure(
  input: StandaloneDiagramInput,
  config: PostextConfig | undefined,
  resolved: ResolvedConfig,
  slotPx: number,
  theme: string | undefined,
  nudge: Readonly<Record<string, DiagramNudge>> | undefined,
): { scale: number; widthPx: number; heightPx: number; minStrokePx: number; minTextPx: number } | undefined {
  const caption = input.caption?.trim();
  const typeId = caption ? diagramsOf(resolved).resourceType : UNNUMBERED_RESOURCE_TYPE_ID;
  const resource = {
    id: 'diagram',
    kind: 'diagram',
    typeId,
    ...(caption ? { caption } : {}),
    ...(input.altText ? { altText: input.altText } : {}),
    placement: { position: 'here' },
    diagram: { format: input.format, source: input.source, ...(theme ? { theme } : {}), ...(nudge && Object.keys(nudge).length > 0 ? { nudge: { ...nudge } } : {}) },
  } as Resource;
  try {
    const types = effectiveResourceTypes(config, [resource]);
    const laid = layoutResourceBlock({
      resource,
      resourceType: types.find((t) => t.id === typeId),
      number: caption ? '1' : '',
      resolved,
      columnWidth: slotPx,
      resourceNumbering: {},
      resourceTypes: types,
      resources: [resource],
    });
    const d = laid.block.score?.diagram;
    if (!d || d.failed) return undefined;
    return { scale: d.scale, widthPx: laid.block.bodyRect.width, heightPx: laid.block.bodyRect.height, minStrokePx: d.minStrokePx, minTextPx: d.minTextPx };
  } catch {
    return undefined;
  }
}

/** A diagram fence of a Markdown text, as `postext diagram` finds it. */
export interface DiagramFenceFound extends StandaloneDiagramInput {
  /** The fence's `#id`, else the id made from its source. */
  id: string;
  /** Offsets of the fence in the text, and the 1-based line of the
   *  first line of its source: a diagram's line `n` is `line + n - 1`. */
  sourceStart: number;
  sourceEnd: number;
  line: number;
}

/** Every diagram fence of `markdown` in the order written, read as the
 *  build reads them under `config` (#2033). */
export function diagramFencesOf(markdown: string, config?: PostextConfig): DiagramFenceFound[] {
  const resolved = resolveAllConfig(config);
  const body = extractFrontmatter(markdown).content;
  // The text after a front matter block: offsets are moved back to it.
  const shift = markdown.endsWith(body) ? markdown.length - body.length : 0;
  const lineAt = (offset: number) => markdown.slice(0, offset).split('\n').length;
  const out: DiagramFenceFound[] = [];
  for (const b of parseMarkdownMemo(body, codeParseOptions(resolved))) {
    const d = b.diagram;
    if (!d) continue;
    const start = (b.sourceStart ?? 0) + shift;
    out.push({
      id: d.id,
      ...standaloneInputOfAttrs(d.source, d.format, d.attrs),
      sourceStart: start,
      sourceEnd: (b.sourceEnd ?? b.sourceStart ?? 0) + shift,
      line: lineAt(start) + 1,
    });
  }
  return out;
}

/** What a fence's attributes give a standalone drawing: its theme, layout
 *  hints, alt text, `size=page` and `width`. */
export function standaloneInputOfAttrs(source: string, format: DiagramFormat, attrs: Readonly<Record<string, string | undefined>>): StandaloneDiagramInput {
  const nudge = readNudgeAttr(attrs.nudge);
  const width = readWidthAttr(attrs.width);
  return {
    source,
    format,
    ...(attrs.theme ? { theme: attrs.theme } : {}),
    ...(nudge ? { nudge } : {}),
    ...(attrs.alt ? { altText: attrs.alt } : {}),
    ...(attrs.caption?.trim() ? { caption: attrs.caption.trim() } : {}),
    ...(attrs.size === 'page' || attrs.span === 'page' ? { span: 'page' as const } : {}),
    ...(width !== undefined ? { width } : {}),
  };
}

/** What a `kind: 'diagram'` resource gives a standalone drawing. */
export function standaloneInputOfResource(resource: Resource): StandaloneDiagramInput | undefined {
  const d = resource.diagram;
  if (resource.kind !== 'diagram' || !d) return undefined;
  const width = resource.placement?.width;
  return {
    source: d.source,
    format: d.format,
    ...(d.theme ? { theme: d.theme } : {}),
    ...(d.nudge && Object.keys(d.nudge).length > 0 ? { nudge: d.nudge } : {}),
    ...(resource.altText ? { altText: resource.altText } : {}),
    ...(resource.caption ? { caption: resource.caption } : {}),
    ...(resource.placement?.span === 'page' ? { span: 'page' as const } : {}),
    ...(width !== undefined ? { width } : {}),
  };
}
