import type { DiagramsConfig, DiagramThemeConfig, ResolvedDiagramsConfig } from '../../types/resources/diagrams.js';
import { dimensionsEqual } from '../shared.js';

/** The defaults of `diagrams` (#1958). */
export const DEFAULT_DIAGRAMS_CONFIG: Omit<ResolvedDiagramsConfig, 'layer' | 'classes' | 'types' | 'themes' | 'sourceStyles'> = {
  enabled: true,
  inputs: ['mermaid', 'dot', 'd2', 'plantuml'],
  theme: 'book',
  resourceType: 'figure',
  fit: 'column',
  minScale: 0.75,
  align: 'center',
  print: { minStrokeWidth: { value: 0.25, unit: 'pt' }, minTextSize: { value: 6, unit: 'pt' }, thickenStrokes: true },
  stepReveal: false,
};

const OWN_KEYS = new Set(['enabled', 'inputs', 'theme', 'resourceType', 'fit', 'minScale', 'align', 'classes', 'types', 'sourceStyles', 'print', 'stepReveal']);

/** Resolve `diagrams` and `diagramThemes`: settings get their defaults, the
 *  style layer (`font`, `node`, `edge` …) is kept as written. */
export function resolveDiagramsConfig(partial: DiagramsConfig | undefined, themes: DiagramThemeConfig[] | undefined): ResolvedDiagramsConfig {
  const d = DEFAULT_DIAGRAMS_CONFIG;
  const p = partial ?? {};
  const layer: Record<string, unknown> = {};
  for (const [k, v] of Object.entries(p)) if (!OWN_KEYS.has(k) && v !== undefined) layer[k] = v;
  return {
    enabled: p.enabled ?? d.enabled,
    inputs: Array.isArray(p.inputs) ? d.inputs.filter((x) => p.inputs!.includes(x)) : [...d.inputs],
    theme: p.theme || d.theme,
    resourceType: p.resourceType || d.resourceType,
    fit: p.fit ?? d.fit,
    minScale: p.minScale !== undefined && p.minScale > 0 && p.minScale <= 1 ? p.minScale : d.minScale,
    align: p.align ?? d.align,
    ...(p.sourceStyles ? { sourceStyles: p.sourceStyles } : {}),
    print: {
      minStrokeWidth: p.print?.minStrokeWidth ?? d.print.minStrokeWidth,
      minTextSize: p.print?.minTextSize ?? d.print.minTextSize,
      thickenStrokes: p.print?.thickenStrokes ?? d.print.thickenStrokes,
    },
    stepReveal: p.stepReveal === true,
    layer,
    classes: p.classes ?? [],
    types: p.types ?? {},
    themes: themes ?? [],
  };
}

/** The diagrams settings of a resolved config: its own when the config
 *  sets `diagrams` or `diagramThemes`, else the defaults. */
export function diagramsOf(resolved: { diagrams?: ResolvedDiagramsConfig }): ResolvedDiagramsConfig {
  return resolved.diagrams ?? DEFAULT_RESOLVED_DIAGRAMS;
}

export const DEFAULT_RESOLVED_DIAGRAMS: ResolvedDiagramsConfig = resolveDiagramsConfig(undefined, undefined);

/** `diagrams` without the values that equal their defaults; undefined when
 *  nothing is left. */
export function stripDiagramsDefaults(diagrams?: DiagramsConfig): DiagramsConfig | undefined {
  if (!diagrams) return undefined;
  const d = DEFAULT_DIAGRAMS_CONFIG;
  const out: DiagramsConfig = { ...diagrams };
  if (out.enabled === d.enabled) delete out.enabled;
  if (out.inputs && d.inputs.every((x) => out.inputs!.includes(x))) delete out.inputs;
  if (out.theme === d.theme) delete out.theme;
  if (out.resourceType === d.resourceType) delete out.resourceType;
  if (out.fit === d.fit) delete out.fit;
  if (out.minScale === d.minScale) delete out.minScale;
  if (out.align === d.align) delete out.align;
  if (out.stepReveal === d.stepReveal) delete out.stepReveal;
  if (out.classes && out.classes.length === 0) delete out.classes;
  if (out.types && Object.keys(out.types).length === 0) delete out.types;
  if (out.print) {
    const print = { ...out.print };
    if (print.minStrokeWidth && dimensionsEqual(print.minStrokeWidth, d.print.minStrokeWidth)) delete print.minStrokeWidth;
    if (print.minTextSize && dimensionsEqual(print.minTextSize, d.print.minTextSize)) delete print.minTextSize;
    if (print.thickenStrokes === d.print.thickenStrokes) delete print.thickenStrokes;
    if (Object.keys(print).length === 0) delete out.print;
    else out.print = print;
  }
  for (const k of Object.keys(out) as (keyof DiagramsConfig)[]) if (out[k] === undefined) delete out[k];
  return Object.keys(out).length > 0 ? out : undefined;
}
