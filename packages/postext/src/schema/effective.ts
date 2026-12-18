// What a configuration comes to once the engine has filled every default in
// (#2428): the value each setting has when the book does not set it, in the
// shape the configuration stores it. The Sandbox's `sandbox_get_config`
// (`effective: true`) and `postext config --effective` both read it, so they
// give the same sections in the same shapes.

import {
  cloneDefaultColorPalette,
  effectiveResourceTypes,
  resolveBrailleConfig,
  resolveCanvasViewerConfig,
  resolveChecksConfig,
  resolveCodeStyleConfig,
  resolveComicsConfig,
  resolveContrastConfig,
  resolveDebugConfig,
  resolveDiagramsConfig,
  resolveDieCutsConfig,
  resolveEpubGenerationConfig,
  resolveExerciseStylesConfig,
  resolveExercisesConfig,
  resolveFolioConfig,
  resolveGlossaryConfig,
  resolveHtmlViewerConfig,
  resolveLineNumbersConfig,
  resolveLinksConfig,
  resolvePdfGenerationConfig,
  resolvePrintConfig,
} from '../defaults/index.js';
import { buildDocument } from '../pipeline/index.js';
import { diagramBookOf } from '../pipeline/resources/diagramResources.js';
import { allThemes, bookColor, flattenTheme, type DiagramBook } from '../diagrams/style.js';
import type { ThemeLayer } from '../diagrams/themes.js';
import type { PostextConfig } from '../types/config.js';
import type { ResolvedConfig } from '../vdt.js';
import type { Resource } from '../types/resources/resources.js';

/** Every top-level section of a configuration, in the order the docs and
 *  the Sandbox list them. `composedViewerLeaf` is left out: hosts set it
 *  for one layout and a book never stores it. */
export const CONFIG_SECTIONS = [
  'page', 'layout', 'bodyText', 'headings', 'tableStyle', 'tableStyles', 'captionStyle', 'diagramStyle', 'diagrams', 'diagramThemes', 'scoreStyle', 'scoreStyles', 'videoStyle',
  'paragraphStyles', 'calloutStyles', 'chipStyles', 'characterStyles', 'markStyles', 'parts', 'headingStyles', 'toc', 'index', 'unorderedLists',
  'orderedLists', 'math', 'footnotes', 'links', 'markdown', 'typography', 'conditions', 'variables', 'glossary', 'crossRefs', 'citations', 'cjk', 'lineNumbers', 'codeStyle', 'header', 'footer',
  'locale', 'direction', 'numerals', 'debug', 'htmlViewer', 'canvasViewer', 'folio', 'production', 'cover', 'dieCuts', 'comics', 'pdfGeneration', 'epubGeneration', 'braille', 'print', 'contrast', 'checks',
  'colorPalette', 'customFonts', 'fontVariations', 'symbolFont', 'resourceTypes', 'numbering', 'pageTemplates', 'chapterStyles', 'labelStyles', 'frameLooks', 'exerciseStyles', 'exercises',
] as const satisfies readonly (keyof PostextConfig)[];

export type ConfigSection = (typeof CONFIG_SECTIONS)[number];

// A section the engine gains must be added above (or, set by hosts only,
// to the exclusion here): this line stops compiling until it is.
const everySection: Exclude<keyof PostextConfig, ConfigSection | 'composedViewerLeaf'> extends never ? true : never = true;
void everySection;

export interface EffectiveConfigOptions {
  /** The language a book that names none is read in (the host's): what
   *  the braille code and the comics' lettering default to. */
  locale?: string;
  /** The book's resources: the resource types they use are listed. */
  resources?: readonly Resource[];
}

/** `config` with every default filled in: each section as the engine
 *  resolves it, with the sections it resolves only when a book sets them
 *  (print, the PDF, the Folio, line numbers, code, links, comics, the
 *  contrast check, diagrams…) resolved too. Throws when the engine cannot
 *  resolve the configuration. */
export function effectiveConfig(config: PostextConfig, options: EffectiveConfigOptions = {}): Record<string, unknown> {
  // An empty document resolves the whole configuration and lays out its
  // running heads, in a millisecond or two.
  const resolved = buildDocument({ markdown: '' }, config).config;
  const documentLocale = resolved.locale ?? resolved.bodyText.hyphenation.tag ?? resolved.bodyText.hyphenation.locale;
  // The engine's own resolution of the exercise settings (only once the
  // book sets them) is no setting: `exerciseStyles` and `exercises` below
  // are; nor is the resolved form of the diagram settings.
  const { exerciseSettings: _resolvedExercises, diagrams: _resolvedDiagrams, ...rest } = resolved;
  void _resolvedExercises;
  void _resolvedDiagrams;
  return {
    ...(rest as unknown as Record<string, unknown>),
    direction: resolved.direction ?? 'ltr',
    numerals: resolved.numerals ?? 'latn',
    colorPalette: resolved.colorPalette ?? cloneDefaultColorPalette(),
    pdfGeneration: resolved.pdfGeneration ?? resolvePdfGenerationConfig(config.pdfGeneration),
    epubGeneration: resolved.epubGeneration ?? resolveEpubGenerationConfig(config.epubGeneration),
    braille: resolveBrailleConfig(config.braille, config.locale ?? options.locale ?? documentLocale),
    print: resolved.print ?? resolvePrintConfig(config.print),
    contrast: resolved.contrast ?? resolveContrastConfig(config.contrast),
    checks: resolved.checks ?? resolveChecksConfig(config.checks),
    folio: resolved.folio ?? resolveFolioConfig(config.folio, resolved.page.sizePreset),
    // Die-cuts (#1565): resolved here while the engine resolves them only
    // where it lays them out.
    dieCuts: (resolved as { dieCuts?: unknown }).dieCuts ?? resolveDieCutsConfig(config.dieCuts),
    lineNumbers: resolved.lineNumbers ?? resolveLineNumbersConfig(config.lineNumbers, resolved.bodyText),
    codeStyle: resolved.codeStyle ?? resolveCodeStyleConfig(config.codeStyle, resolved.bodyText),
    links: resolved.links ?? resolveLinksConfig(config.links),
    comics: resolved.comics ?? resolveComicsConfig(config.comics, documentLocale),
    debug: resolveDebugConfig(config.debug),
    htmlViewer: resolveHtmlViewerConfig(config.htmlViewer),
    canvasViewer: resolveCanvasViewerConfig(config.canvasViewer),
    resourceTypes: effectiveResourceTypes(config, options.resources ?? []),
    // Composed pages (#853): lists the engine resolves only when set.
    pageTemplates: resolved.pageTemplates ?? [],
    labelStyles: resolved.labelStyles ?? [],
    frameLooks: resolved.frameLooks ?? [],
    // Exercises (#1226): resolved apart from the layout, in the document
    // language; the words the engine prints are no setting.
    exerciseStyles: resolveExerciseStylesConfig(config.exerciseStyles, documentLocale, resolved.colorPalette),
    exercises: exerciseSettings(config, documentLocale),
    glossary: resolved.glossary ?? resolveGlossaryConfig(config.glossary),
    markdown: { compat: 'gfm', mathml: true, ...config.markdown },
    // Diagrams (#2428): the settings with their defaults and the look of
    // the book's theme under the book's own keys.
    diagrams: effectiveDiagrams(config, resolved),
    diagramThemes: config.diagramThemes ?? [],
    ...(config.typography !== undefined ? { typography: config.typography } : {}),
    ...(config.conditions !== undefined ? { conditions: config.conditions } : {}),
    ...(config.variables !== undefined ? { variables: config.variables } : {}),
    ...(config.customFonts !== undefined ? { customFonts: config.customFonts } : {}),
    ...(config.fontVariations !== undefined ? { fontVariations: config.fontVariations } : {}),
    ...(config.production !== undefined ? { production: config.production } : {}),
    ...(config.cover !== undefined ? { cover: config.cover } : {}),
    ...(config.chapterStyles !== undefined ? { chapterStyles: config.chapterStyles } : {}),
    ...(config.numbering !== undefined ? { numbering: config.numbering } : {}),
    ...(config.symbolFont !== undefined ? { symbolFont: config.symbolFont } : {}),
    ...(config.locale !== undefined ? { locale: config.locale } : {}),
  };
}

/** The book's exercise settings as the engine reads them, without the
 *  words and language the resolution carries along. */
function exerciseSettings(config: PostextConfig, locale: string | undefined): Record<string, unknown> {
  const settings: Partial<ReturnType<typeof resolveExercisesConfig>> = { ...resolveExercisesConfig(config.exercises, locale) };
  delete settings.words;
  delete settings.language;
  return settings;
}

const isRecord = (v: unknown): v is Record<string, unknown> => typeof v === 'object' && v !== null && !Array.isArray(v);

/** `diagrams` as it draws: its settings with their defaults, and the
 *  style keys (`font`, `node`, `edge`, `group`, `note`, `spacing`,
 *  `textColor`, `background`, `palette`) of the book's theme with the
 *  book's own over them. Theme colours are read against the book (its
 *  text colour, its diagram ink), as the diagrams are drawn. `classes` and
 *  `types` are the book's own. */
function effectiveDiagrams(config: PostextConfig, resolved: ResolvedConfig): Record<string, unknown> {
  const settings = resolveDiagramsConfig(config.diagrams, config.diagramThemes);
  const { singleInk: _singleInk, ...book } = diagramBookOf(resolved);
  void _singleInk;
  const flat = flattenTheme(settings.theme, allThemes(settings));
  const color = (c: string) => (c === 'none' ? 'none' : { hex: bookColor(c, book as DiagramBook, c), model: 'hex' });
  const layerOf = (layer: ThemeLayer): Record<string, unknown> => {
    const out: Record<string, unknown> = {};
    for (const [key, value] of Object.entries(layer)) {
      if (value === undefined) continue;
      if (key === 'textColor' || key === 'background') out[key] = color(value as string);
      else if (key === 'palette') out[key] = (value as string[]).map(color);
      else if (isRecord(value)) {
        const group: Record<string, unknown> = {};
        for (const [k, v] of Object.entries(value)) {
          if (v === undefined) continue;
          group[k] = typeof v === 'string' && /(?:fill|stroke|color|Color|labelBackground)$/.test(k) ? color(v) : v;
        }
        out[key] = group;
      }
    }
    return out;
  };
  const style = layerOf(flat.layer);
  // The book's own keys over its theme's, key group by key group.
  for (const [key, value] of Object.entries(settings.layer)) {
    if (value === undefined) continue;
    style[key] = isRecord(value) && isRecord(style[key]) ? { ...(style[key] as Record<string, unknown>), ...value } : value;
  }
  const { layer: _layer, themes: _themes, ...own } = settings;
  void _layer;
  void _themes;
  return {
    ...own,
    ...(own.sourceStyles === undefined && flat.spec.sourceStyles ? { sourceStyles: flat.spec.sourceStyles } : {}),
    ...style,
    classes: own.classes,
    types: own.types,
  };
}
