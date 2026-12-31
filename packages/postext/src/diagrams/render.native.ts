// Public synchronous diagram drawing. The session owns parsing, layout
// and paint. A host-supplied measure is called between native requests,
// so even a measure that uses Postext never re-enters a borrowed worker.
import { measurementGeneration } from '../measure/canvas/state.js';
import { paragraphSession } from '../pipeline/nativeDesk.js';
import { measuredFaceRevision } from '../shaping/measuredFiles.js';
import type { DiagramFormat } from './parse.js';
import type { Measure, TextFace } from './text.js';
import type { DiagramRenderOptions, DiagramRender } from './types.js';

export type { DiagramFormat } from './parse.js';
export type { DiagramRenderOptions } from './types.js';

interface Label {
  text: string;
  face: TextFace;
}

const encode = new TextEncoder();
const cache = new Map<string, DiagramRender>();
const measures = new WeakMap<Measure, number>();
let next = 0;

export function clearDiagramCache(): void {
  cache.clear();
}

function identity(measure: Measure): number {
  const saved = measures.get(measure);
  if (saved !== undefined) return saved;
  measures.set(measure, ++next);
  return next;
}

/** Draw in the registered fonts, or in a caller's own label metrics. */
export function renderDiagram(source: string, format: DiagramFormat, opts: DiagramRenderOptions): DiagramRender {
  const { diagrams, book, theme, width, lang, nudge, measure } = opts;
  // The resolved style layer stores the same font, node and edge keys
  // a book writes directly under `diagrams`.
  const { layer, ...settings } = diagrams;
  const input = { source, format, diagrams: { ...settings, ...layer }, book, theme, width, lang, nudge };
  const request = JSON.stringify(input);
  const key = `${measurementGeneration()}/${measuredFaceRevision()}/${measure ? identity(measure) : 0}/${request}`;
  const hit = cache.get(key);
  if (hit) return hit;

  const widths: (Label & { width: number })[] = [];
  const answered = measure && new Set<string>();
  for (;;) {
    const payload = measure ? JSON.stringify({ ...input, widths }) : request;
    const reply = paragraphSession().request<DiagramRender | { measure: Label[] }>(
      'diagramRender', { bundledFallbacks: true }, encode.encode(payload),
    );
    if (!('measure' in reply)) {
      if (cache.size >= 400) cache.delete(cache.keys().next().value!);
      cache.set(key, reply);
      return reply;
    }
    if (!measure || !answered || !reply.measure.length) throw new Error('postext: missing diagram measure');
    for (const label of reply.measure) {
      const name = JSON.stringify(label);
      if (answered.has(name)) throw new Error('postext: repeated diagram label query');
      answered.add(name);
      const advance = measure(label.text, { ...label.face });
      if (!(advance >= 0 && Number.isFinite(advance))) throw new RangeError('postext: invalid diagram label width');
      widths.push({ ...label, width: advance });
    }
  }
}
