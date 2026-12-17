// One diagram by itself (#2033): what `postext diagram --json` reports,
// for the book open in the Sandbox, without laying the book out.

import { diagramFencesOf, renderDiagramFor, standaloneInputOfResource, type StandaloneDiagram, type StandaloneDiagramInput, type DiagramFormat, type DiagramFenceFound } from 'postext';
import { chapterOf, layoutConfig, type SandboxToolHost } from '../host.js';
import { ToolError, imageResult, type WebMcpTool } from '../modelContext.js';

const round = (v: number, k = 10) => Math.round(v * k) / k;

/** The entry `postext diagram --json` gives (its schema at
 *  /schemas/postext-diagram.schema.json), less the digest and output. */
export function diagramReport(id: string, source: string, input: StandaloneDiagramInput, d: StandaloneDiagram, caption?: string): Record<string, unknown> {
  const mm = (px: number) => round((px * 25.4) / d.dpi);
  const pt = (px: number) => round((px * 72) / d.dpi, 100);
  const r = d.render;
  return {
    id,
    source,
    format: input.format,
    ...(r.kind ? { kind: r.kind } : {}),
    theme: d.theme,
    ...(caption ? { caption } : {}),
    width: { context: d.context, columnPx: round(d.columnPx), columnMm: mm(d.columnPx), slotPx: round(d.slotPx), slotMm: mm(d.slotPx) },
    naturalPx: { width: round(r.drawing.widthPx), height: round(r.drawing.heightPx) },
    scale: round(d.scale, 1000),
    printedMm: { width: mm(d.widthPx), height: mm(d.heightPx) },
    minStrokePt: pt(d.minStrokePx),
    minTextPt: pt(d.minTextPx),
    alt: d.alt,
    ...(r.description ? { description: r.description } : {}),
    ...(r.nodes ? { nodes: r.nodes.map((n) => ({ ...n, x: round(n.x), y: round(n.y), w: round(n.w), h: round(n.h) })) } : {}),
    ...(r.em ? { em: round(r.em, 100) } : {}),
    ...(d.nudge ? { nudge: { ...d.nudge } } : {}),
    failed: d.failed,
    warnings: d.problems.map((p) => ({ kind: 'diagram', ...p, ...(p.line !== undefined ? { sourceLine: p.line } : {}) })),
  };
}

/** The drawing as a picture `widthPx` wide, on the page's paper. */
async function diagramImage(d: StandaloneDiagram, widthPx: number): Promise<{ base64: string; mimeType: string }> {
  const natural = d.render.drawing;
  const svg = natural.svg.replace(/currentColor/g, d.ink);
  const blob = new Blob([svg], { type: 'image/svg+xml' });
  const url = URL.createObjectURL(blob);
  try {
    const img = new Image();
    await new Promise<void>((resolve, reject) => { img.onload = () => resolve(); img.onerror = () => reject(new Error('the SVG did not load')); img.src = url; });
    const w = Math.max(1, Math.round(widthPx));
    const h = Math.max(1, Math.round((w * natural.heightPx) / natural.widthPx));
    const canvas = document.createElement('canvas');
    canvas.width = w;
    canvas.height = h;
    const ctx = canvas.getContext('2d')!;
    ctx.fillStyle = d.paper;
    ctx.fillRect(0, 0, w, h);
    ctx.drawImage(img, 0, 0, w, h);
    const data = canvas.toDataURL('image/png');
    return { base64: data.slice(data.indexOf(',') + 1), mimeType: 'image/png' };
  } finally {
    URL.revokeObjectURL(url);
  }
}

export function diagramTools(host: SandboxToolHost): WebMcpTool[] {
  const { store } = host;
  const renderDiagramTool: WebMcpTool = {
    name: 'sandbox_render_diagram',
    title: 'Sandbox: one diagram by itself',
    description: 'One diagram written as code (Mermaid, Graphviz DOT, D2, PlantUML) drawn as the book sets it, without laying the book out: in its faces, ink, diagrams settings and themes, at the width of the column it prints in (or the text block for size=page), fitted to the page with its caption, as postext diagram --json does. Name it by id (a fence\'s #id or a diagram resource\'s id; with chapter, among that chapter\'s fences) or pass source and format to try a diagram before it is written. The answer is a JSON text with its scale, printed size in mm, thinnest stroke and smallest word in pt, alt text, its boxes (nodes, in px of the natural drawing, and em, for layout hints) and the problems sandbox_get_warnings would report for it (syntaxError, scaled, hairline, textTooSmall, staleHint…), the same fields as the command line; with output "png" (default) and image true, a PNG of the drawing (its words in the browser\'s faces); with output "svg", the resolved SVG markup in svg without rasterisation. nudge tries layout hints ({"B": {"x": 1.5, "y": -1}}) without writing them; sandbox_edit_text writes the fence.',
    inputSchema: {
      type: 'object',
      properties: {
        id: { type: 'string', description: 'The diagram: a fence\'s #id or a diagram resource\'s id. Left out with source: the diagram passed. Left out with neither: the chapter\'s only diagram.' },
        chapter: { type: ['integer', 'string'], description: 'Look among this chapter\'s fences only: its position (from 1), title or id.' },
        source: { type: 'string', description: 'A diagram\'s code, drawn instead of one of the book.' },
        format: { type: 'string', enum: ['mermaid', 'dot', 'd2', 'plantuml'], description: 'The language of source (default mermaid).' },
        width: { type: 'string', description: 'column (default), page, a share such as 60%, or a length such as 80mm.' },
        fit: { type: 'string', enum: ['column', 'natural'], description: 'Override diagrams.fit.' },
        theme: { type: 'string', description: 'Override the diagram\'s theme.' },
        nudge: { type: 'object', description: 'Layout hints to try, by node name: { "B": { "x": 1.5, "y": -1 } } in em.', additionalProperties: { type: 'object', properties: { x: { type: 'number' }, y: { type: 'number' } }, additionalProperties: false } },
        output: { type: 'string', enum: ['png', 'svg'], description: 'Output format: png (default, rasterised when image is true) or svg (returns the resolved SVG markup in svg without rasterisation).' },
        image: { type: 'boolean', description: 'Add a PNG of the drawing when output is png (default true).' },
        imageWidth: { type: 'integer', minimum: 160, maximum: 2400, description: 'Width of the PNG in pixels (default 900).' },
      },
      additionalProperties: false,
    },
    annotations: { readOnlyHint: true },
    execute: async (args) => {
      const state = store.getSnapshot();
      const config = layoutConfig(state);
      let input: StandaloneDiagramInput;
      let id = (args.id as string | undefined) ?? 'diagram';
      let source = 'source';
      let caption: string | undefined;
      if (typeof args.source === 'string') {
        input = { source: args.source, format: ((args.format as DiagramFormat | undefined) ?? 'mermaid') };
      } else {
        const chapters = args.chapter !== undefined ? [chapterOf(state, args.chapter)] : state.chapters.map((chapter, index) => ({ chapter, index }));
        const found: { id: string; input: StandaloneDiagramInput; source: string; caption?: string }[] = [];
        for (const { chapter, index } of chapters) {
          for (const f of diagramFencesOf(chapter.markdown, config)) {
            found.push({ id: f.id, input: standaloneOf(f), source: `chapter ${index + 1}, line ${f.line}`, ...(f.caption ? { caption: f.caption } : {}) });
          }
        }
        if (args.chapter === undefined) {
          for (const r of state.resources) {
            if (r.kind !== 'diagram' || found.some((f) => f.id === r.id)) continue;
            const ri = standaloneInputOfResource(r);
            if (ri) found.push({ id: r.id, input: ri, source: 'resource', ...(r.caption ? { caption: r.caption } : {}) });
          }
        }
        const want = args.id as string | undefined;
        const hit = want !== undefined
          ? found.find((f) => f.id === want) ?? found.find((f) => f.id === `fig:${want}`)
          : found.length === 1 ? found[0] : undefined;
        if (!hit) {
          throw new ToolError(found.length === 0
            ? 'The book has no diagram there.'
            : `${want !== undefined ? `No diagram with id ${JSON.stringify(want)}.` : 'Name one diagram with id.'} The diagrams: ${found.map((f) => f.id).join(', ')}.`);
        }
        ({ id, input, source } = hit);
        caption = hit.caption;
      }
      const width = typeof args.width === 'string' ? parseWidth(args.width) : undefined;
      const d = renderDiagramFor(input, config, {
        ...(width !== undefined ? { width } : {}),
        ...(args.fit ? { fit: args.fit as 'column' | 'natural' } : {}),
        ...(args.theme ? { theme: args.theme as string } : {}),
        ...(args.nudge ? { nudge: args.nudge as Record<string, { x: number; y: number }> } : {}),
      });
      const report = diagramReport(id, source, input, d, caption);
      if (args.output === 'svg') {
        const svg = d.render.drawing.svg.replace(/currentColor/g, d.ink);
        return { ...report, svg };
      }
      const images = args.image === false || d.failed ? [] : [await diagramImage(d, (args.imageWidth as number | undefined) ?? 900)];
      return imageResult(report, images);
    },
  };
  return [renderDiagramTool];
}

/** A found fence as the input renderDiagramFor takes. */
function standaloneOf(f: DiagramFenceFound): StandaloneDiagramInput {
  const out: Record<string, unknown> = { ...f };
  for (const k of ['id', 'sourceStart', 'sourceEnd', 'line']) delete out[k];
  return out as unknown as StandaloneDiagramInput;
}

/** `width` as renderDiagramFor takes it. */
function parseWidth(v: string): 'column' | 'page' | number | { value: number; unit: 'mm' | 'cm' | 'in' | 'pt' | 'px' } {
  const t = v.trim();
  if (t === 'column' || t === 'page') return t;
  const share = /^(\d+(?:\.\d+)?)%$/.exec(t);
  if (share) return Number(share[1]) / 100;
  const len = /^(\d+(?:\.\d+)?)(mm|cm|in|pt|px)$/.exec(t);
  if (len) return { value: Number(len[1]), unit: len[2] as 'mm' };
  throw new ToolError(`width ${JSON.stringify(v)}: column, page, a share such as 60% or a length such as 80mm.`);
}
