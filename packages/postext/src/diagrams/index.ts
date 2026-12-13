// Diagrams and charts written as code (#1958).
export { renderDiagram, clearDiagramCache, type DiagramFormat, type DiagramRenderOptions } from './render.js';
export { parseMermaid, MERMAID_TYPES, MERMAID_OTHER_TYPES } from './mermaid/index.js';
export { parseDiagram, DIAGRAM_FORMATS, DIAGRAM_FORMAT_NAMES, type DiagramParse } from './parse.js';
export { BUILTIN_THEMES, BUILTIN_THEME_IDS, MERMAID_THEME_NAMES } from './themes.js';
export { diagramPaintStyle, type DiagramBook, type DiagramPaintStyle } from './style.js';
export { describeDiagram } from './alt.js';
export type { DiagramRender, DiagramWarning, DiagramNodeBox, DiagramNudge } from './types.js';
/** Layout hints as the `nudge` fence attribute writes them (#1972). */
export { readNudgeAttr, writeNudgeAttr } from '../parse/diagramFence.js';
export type * from './model.js';

/** The fenced-block languages read as diagrams, with their format. */
export { DIAGRAM_FENCE_LANGUAGES as DIAGRAM_LANGUAGES } from '../parse/diagramFence.js';

/** Whether `markdown` may hold a diagram fence (any language, #1969). */
export function markdownHasDiagram(markdown: string): boolean {
  return /^[ \t]{0,3}(?:`{3,}|~{3,})[ \t]*(?:mermaid|dot|graphviz|d2|plantuml|puml)\b/im.test(markdown);
}

/** Whether `markdown` may hold a fence in a diagram language read since
 *  #1969 (DOT, D2, PlantUML). */
export function markdownHasDiagramInput(markdown: string): boolean {
  return /^[ \t]{0,3}(?:`{3,}|~{3,})[ \t]*(?:dot|graphviz|d2|plantuml|puml)\b/im.test(markdown);
}
/** The book a diagram is drawn for and the look it takes (#1958). */
export { diagramBookOf, diagramLookOf } from '../pipeline/resources/diagramResources.js';
/** One diagram drawn by itself, as the book would set it (#2033). */
export { renderDiagramFor, diagramSizeProblems, diagramSlotsOf, diagramFencesOf, standaloneInputOfAttrs, standaloneInputOfResource, type DiagramFenceFound, type DiagramWidthContext, type DiagramProblemReport, type StandaloneDiagram, type StandaloneDiagramInput, type StandaloneDiagramOptions } from '../pipeline/resources/diagramStandalone.js';
/** What a `diagram` warning reports (#1958). */
export type { DiagramProblem } from '../vdt/contentWarnings/layout.js';
