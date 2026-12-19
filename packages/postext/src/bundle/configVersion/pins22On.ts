// Pins for configurations stored under rules 22 and later: the line breaker
// of the HTML viewer.
import type { PostextConfig, HtmlViewerConfig, MarkdownConfig, DiagramsConfig, BodyTextConfig, PageConfig, PageNumberingConfig } from '../../types.js';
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
 * A configuration written for postext 1.133 or earlier whose text may hold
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

/**
 * A configuration written for postext 1.133 or earlier that sets its first
 * paragraphs flush (`bodyText.indentAfterHeading: false`) and whose text
 * may hold a box, pinned to indenting the first paragraph of a box (#2020):
 * `bodyText.indentFirstInBox: true`, so a box after a paragraph still
 * opens with the indent it was laid out with (a box right after a heading
 * was flush then and stays so). One that indents after headings, or names
 * the setting already, is returned as it is (the same object).
 */
export function pinLegacyBoxFirstIndent<T extends Partial<PostextConfig>>(config: T): T {
  const body: BodyTextConfig = isRecord(config.bodyText) ? config.bodyText : {};
  if (body.indentAfterHeading !== false || body.indentFirstInBox !== undefined) return config;
  return { ...config, bodyText: { ...body, indentFirstInBox: true } };
}

/**
 * A configuration written for postext 1.133 or earlier whose text may give
 * an article's first page (`article.fpage`), pinned to numbering its pages
 * from `page.pageNumbering.startAt` alone (#2021):
 * `page.pageNumbering.fromArticle: false`, so its folios keep the numbers
 * they were laid out with. A configuration that names the setting already
 * is returned as it is (the same object).
 */
export function pinLegacyArticlePageNumbers<T extends Partial<PostextConfig>>(config: T): T {
  const page: PageConfig = isRecord(config.page) ? config.page : {};
  const numbering: PageNumberingConfig = isRecord(page.pageNumbering) ? page.pageNumbering : {};
  if (numbering.fromArticle !== undefined) return config;
  return { ...config, page: { ...page, pageNumbering: { ...numbering, fromArticle: false } } };
}

/**
 * A configuration written for postext 1.136 or earlier whose text may hold
 * a `<math>` element, pinned to printing its markup as text (#2105):
 * `markdown.mathml: false`, as it was laid out. A configuration that names
 * the setting already is returned as it is (the same object).
 */
export function pinLegacyMathML<T extends Partial<PostextConfig>>(config: T): T {
  const markdown: MarkdownConfig = isRecord(config.markdown) ? config.markdown : {};
  if (markdown.mathml !== undefined) return config;
  return { ...config, markdown: { ...markdown, mathml: false } };
}

/**
 * A configuration written for postext 1.147 or earlier whose text may hold
 * a diagram fence, pinned to the strokes its themes set (#2429):
 * `diagrams.print.thickenStrokes: false`, so a diagram scaled down to its
 * column keeps the strokes it was laid out with (and their `hairline`
 * warnings). A configuration that names the setting already, or draws no
 * diagram (`diagrams.enabled: false`), is returned as it is (the same
 * object).
 */
/**
 * A configuration written for postext 1.148 or earlier whose text may hold
 * a line ending in two spaces with another after it (#2431):
 * `markdown.trailingSpaceBreaks: false`, so those lines still join with a
 * space. A configuration that names the setting already, or reads no
 * GitHub-flavoured Markdown (`markdown.compat: 'none'`), is returned as
 * it is (the same object).
 */
export function pinLegacySpaceBreaks<T extends Partial<PostextConfig>>(config: T): T {
  const markdown: MarkdownConfig = isRecord(config.markdown) ? config.markdown : {};
  if (markdown.trailingSpaceBreaks !== undefined || markdown.compat === 'none') return config;
  return { ...config, markdown: { ...markdown, trailingSpaceBreaks: false } };
}

/**
 * A configuration written for postext 1.148 or earlier whose text may hold
 * code (#2432): `codeStyle.lineNumberColor: '#8a8a8a'`, the ink its line
 * numbers and wrap marks were printed in. A configuration that names the
 * colour already, or sets no listing (`codeStyle.blocks: false`), is
 * returned as it is (the same object).
 */
export function pinLegacyCodeInk<T extends Partial<PostextConfig>>(config: T): T {
  const codeStyle = isRecord(config.codeStyle) ? config.codeStyle : {};
  // One that reads its fences as text (stored under 9) sets no listing.
  if (codeStyle.lineNumberColor !== undefined || codeStyle.blocks === false) return config;
  return { ...config, codeStyle: { ...codeStyle, lineNumberColor: { hex: '#8a8a8a', model: 'hex' } } };
}

export function pinLegacyDiagramStrokes<T extends Partial<PostextConfig>>(config: T): T {
  const diagrams: DiagramsConfig = isRecord(config.diagrams) ? config.diagrams : {};
  const print = isRecord(diagrams.print) ? diagrams.print : {};
  // One that draws no diagram (stored under 24, its fences read as code)
  // has no stroke to keep.
  if (print.thickenStrokes !== undefined || diagrams.enabled === false) return config;
  return { ...config, diagrams: { ...diagrams, print: { ...print, thickenStrokes: false } } };
}
