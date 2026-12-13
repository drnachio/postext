// Pins for configurations stored under rules 22 and later: the line breaker
// of the HTML viewer.
import type { PostextConfig, HtmlViewerConfig, MarkdownConfig, DiagramsConfig } from '../../types.js';
import { isRecord } from './contentChecks.js';

/**
 * A configuration written for postext 1.67 or earlier, pinned to the line
 * breaker its screen edition used (#1400): `htmlViewer.optimalLineBreaking:
 * false`, the HTML viewer setting its lines one by one, each filled before
 * the next, whatever `bodyText.optimalLineBreaking` said, where today it
 * breaks them with Knuth–Plass as the canvas and the PDF do. Every such
 * configuration gets it: the viewer sets every paragraph, and the canvas
 * and the PDF are not touched. A configuration that names the setting
 * already is returned as it is (the same object).
 */
export function pinLegacyHtmlViewerBreaking<T extends Partial<PostextConfig>>(config: T): T {
  const viewer: HtmlViewerConfig = isRecord(config.htmlViewer) ? config.htmlViewer : {};
  if (viewer.optimalLineBreaking !== undefined) return config;
  return { ...config, htmlViewer: { ...viewer, optimalLineBreaking: false } };
}

/**
 * A configuration written for postext 1.118 or earlier whose text may hold
 * GitHub-flavoured Markdown, pinned to Postext Markdown alone (#1950):
 * `markdown.compat: 'none'`, so its pipe tables, thematic breaks,
 * reference links and autolinks still print as text and its images are
 * still left out, as they were laid out. A configuration that names the
 * setting already is returned as it is (the same object).
 */
export function pinLegacyMarkdown<T extends Partial<PostextConfig>>(config: T): T {
  const markdown: MarkdownConfig = isRecord(config.markdown) ? config.markdown : {};
  if (markdown.compat !== undefined) return config;
  return { ...config, markdown: { ...markdown, compat: 'none' } };
}

/**
 * A configuration written for postext 1.119 or earlier whose text may hold
 * a ```` ```mermaid ```` fence, pinned to reading it as code (#1958):
 * `diagrams.enabled: false`, so the fence still prints as the listing it
 * was laid out as. A configuration that names the setting already is
 * returned as it is (the same object).
 */
export function pinLegacyDiagramFences<T extends Partial<PostextConfig>>(config: T): T {
  const diagrams: DiagramsConfig = isRecord(config.diagrams) ? config.diagrams : {};
  if (diagrams.enabled !== undefined) return config;
  return { ...config, diagrams: { ...diagrams, enabled: false } };
}

/**
 * A configuration written for postext 1.137 or earlier whose text may hold
 * a ```` ```dot ````, ```` ```graphviz ````, ```` ```d2 ````,
 * ```` ```plantuml ```` or ```` ```puml ```` fence, pinned to reading them
 * as code (#1969): `diagrams.inputs: ['mermaid']`, so those fences still
 * print as the listings they were laid out as. A configuration that names
 * the setting already is returned as it is (the same object).
 */
export function pinLegacyDiagramInputs<T extends Partial<PostextConfig>>(config: T): T {
  const diagrams: DiagramsConfig = isRecord(config.diagrams) ? config.diagrams : {};
  if (diagrams.inputs !== undefined) return config;
  return { ...config, diagrams: { ...diagrams, inputs: ['mermaid'] } };
}
