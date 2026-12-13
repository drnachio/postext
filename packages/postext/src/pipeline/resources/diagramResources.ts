// Diagram resources (#1958): a diagram or chart written as code, drawn by
// Postext at the size the book's fonts give it and set in its column like
// a figure. The drawing is one vector system, painted by every output the
// way a music example is.
import type { DiagramTypeName, PostextConfig, Resource } from '../../types.js';
import type { ResolvedConfig, VDTResourceDiagram, VDTResourceScore } from '../../vdt.js';
import { dimensionToPx } from '../../units.js';
import { renderDiagram } from '../../diagrams/render.js';
import { diagramPaintStyle, type DiagramBook, type DiagramPaintStyle } from '../../diagrams/style.js';
import { diagramsOf } from '../../defaults/resources/diagrams.js';
import { resolvedCodeStyle } from '../../defaults/text/codeStyle.js';
import { resolveAllConfig, resolvedLocale } from '../config.js';

/** The `diagram` warning's problem for each renderer warning. */
export const DIAGRAM_PROBLEM_OF: Readonly<Record<string, string>> = {
  diagramSyntaxError: 'syntaxError',
  diagramTypeUnsupported: 'typeUnsupported',
  diagramStyleIgnored: 'styleIgnored',
  diagramUnknownClass: 'unknownClass',
  diagramUnknownTheme: 'unknownTheme',
  chartDataMissing: 'chartDataMissing',
  diagramStaleHint: 'staleHint',
};

/** The book a diagram is drawn for: its dpi, faces, text colour and ink. */
export function diagramBookOf(resolved: ResolvedConfig): DiagramBook {
  const dpi = resolved.page.dpi;
  const single = resolved.diagramStyle?.singleInk;
  return {
    dpi,
    bodyFamily: resolved.bodyText.fontFamily,
    bodySizePx: dimensionToPx(resolved.bodyText.fontSize, dpi),
    monoFamily: resolvedCodeStyle(resolved).fontFamily,
    textHex: resolved.bodyText.color.hex,
    inkHex: resolved.diagramStyle?.inkColor?.hex ?? resolved.bodyText.color.hex,
    ...(single ? { singleInk: resolved.diagramStyle.inkColor.hex } : {}),
  };
}

/** Lay a diagram resource out at most `widthPx` wide: the drawing at its
 *  own size, scaled down to the column when `diagrams.fit` is `'column'`. */
export function layoutDiagramResource(
  resource: Resource,
  resolved: ResolvedConfig,
  widthPx: number,
): { width: number; height: number; score: VDTResourceScore } {
  const spec = resource.diagram!;
  const diagrams = diagramsOf(resolved);
  const render = renderDiagram(spec.source, spec.format, {
    diagrams,
    book: diagramBookOf(resolved),
    ...(spec.theme ? { theme: spec.theme } : {}),
    width: Math.max(40, widthPx),
    lang: resolvedLocale(resolved),
    ...(spec.nudge && Object.keys(spec.nudge).length > 0 ? { nudge: spec.nudge } : {}),
  });
  const warnings: VDTResourceDiagram['warnings'] = render.warnings.map((w) => ({
    problem: DIAGRAM_PROBLEM_OF[w.kind] ?? w.kind,
    ...(w.name ? { name: w.name } : {}),
    ...(w.line ? { line: w.line } : {}),
    ...(w.text ? { text: w.text } : {}),
  }));
  const natural = render.drawing.widthPx;
  const naturalH = render.drawing.heightPx;
  if (render.failed || !(natural > 0) || !(naturalH > 0)) {
    // Nothing to draw: a low grey box the width of the column says so.
    const h = Math.max(24, dimensionToPx(resolved.bodyText.fontSize, resolved.page.dpi) * 3);
    return {
      width: widthPx,
      height: h,
      score: { systems: [], color: resolved.bodyText.color.hex, diagram: { scale: 1, failed: true, warnings, minStrokePx: 0, minTextPx: 0 } },
    };
  }
  const scale = diagrams.fit === 'column' && natural > widthPx ? widthPx / natural : 1;
  const width = natural * scale;
  const height = naturalH * scale;
  const alt = resource.altText?.trim() || render.alt;
  // Step by step in the HTML output (#1971): the resource's own choice,
  // else the book's.
  const reveal = (render.steps ?? 0) > 1 && (spec.reveal ? spec.reveal === 'steps' : diagrams.stepReveal);
  return {
    width,
    height,
    score: {
      systems: [{ system: render.drawing, y: 0, width: natural, height: naturalH }],
      color: resolved.bodyText.color.hex,
      ...(alt ? { alt } : {}),
      diagram: {
        ...(render.kind ? { type: render.kind } : {}),
        scale,
        ...(render.description ? { description: render.description } : {}),
        warnings,
        minStrokePx: render.minStroke * scale,
        minTextPx: render.minText * scale,
        ...(render.nodes ? { nodes: render.nodes } : {}),
        ...(render.em ? { em: render.em } : {}),
        ...(render.steps ? { steps: render.steps, ...(reveal ? { reveal: true } : {}) } : {}),
      },
    },
  };
}

/** The look a diagram of `type` takes under `config` (#1958): the theme's
 *  colours, faces and sizes, with the book's own layers over it, in px at
 *  the page's dpi. `theme` picks another theme, as a fence's `theme` does.
 *  For hosts that show a book's diagram style (the Sandbox's settings). */
export function diagramLookOf(config: PostextConfig | undefined, type: DiagramTypeName = 'flowchart', theme?: string): DiagramPaintStyle & { dpi: number } {
  const resolved = resolveAllConfig(config);
  const book = diagramBookOf(resolved);
  return { ...diagramPaintStyle(diagramsOf(resolved), book, type, theme), dpi: book.dpi };
}
