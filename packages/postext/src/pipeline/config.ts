import { fillConfigVariables } from '../conditions/configVariables.js';
import { reviewStyles } from '../conditions/review.js';
import { audienceOf, hasConditions, resolveConditionsConfig } from '../defaults/structure/conditions.js';
import { resolveGlossaryConfig } from '../defaults/structure/glossary.js';
import { resolveDiagramsConfig } from '../defaults/resources/diagrams.js';
import type { DigitSystem, PostextConfig, ResolvedDieCutsConfig, ResolvedHeadingLevelConfig } from '../types.js';
import { resolveExerciseStylesConfig, resolveExercisesConfig } from '../defaults/boxes/exercises.js';
import { columnCountUsed, layoutColumnCount, MULTIPLE_COLUMNS_MAX, MULTIPLE_COLUMNS_MIN } from '../defaults/layout.js';
import { separatePrintColors } from '../color/inks.js';
import { checkConfigShapes } from '../checks/configShapes.js';

export { columnCountUsed, layoutColumnCount, MULTIPLE_COLUMNS_MAX, MULTIPLE_COLUMNS_MIN };
export { balancingOnByDefault, avoidWidowsByDefault, avoidOrphansByDefault };
import {
  resolvePageConfig,
  resolveLayoutConfig,
  resolveBodyTextConfig,
  resolveHeadingsConfig,
  resolveTableStyleConfig,
  resolveTableStylesConfig,
  resolveCaptionStyleConfig,
  resolveDiagramStyleConfig,
  resolveScoreStyleConfig,
  resolveScoreStylesConfig,
  resolveVideoStyleConfig,
  resolveParagraphStylesConfig,
  resolveCalloutStylesConfig,
  resolveChipStylesConfig,
  resolveCharacterStylesConfig,
  resolveMarkStylesConfig,
  resolveUnorderedListsConfig,
  resolveOrderedListsConfig,
  resolveMathConfig,
  resolveHeaderFooterConfig,
  resolvePartsConfig,
  resolveHeadingStylesConfig,
  resolveTocConfig,
  resolveIndexConfig,
  resolveFootnotesConfig,
  resolveLineNumbersConfig,
  resolveCodeStyleConfig,
  resolveCrossRefsConfig,
  resolveLinksConfig,
  resolveCitationsConfig,
  resolveCjkConfig,
  resolvePdfGenerationConfig,
  resolveEpubGenerationConfig,
  resolvePrintConfig,
  resolveContrastConfig,
  resolveChecksConfig,
  resolveFolioConfig,
  resolveDieCutsConfig,
  resolveComicsConfig,
  comicReadingDirection,
  mergeCaptionStyle,
  tintPaperOf,
  applyPaletteToConfig,
  applyPaletteToResolvedConfig,
  DEFAULT_LAYOUT_CONFIG,
  balancingOnByDefault,
  avoidWidowsByDefault,
  avoidOrphansByDefault,
} from '../defaults/index.js';
import { dimensionToPx } from '../units.js';
import { folioOfBook } from '../production/folio.js';
import { hasDieCuts } from '../defaults/dieCuts.js';
import { applyCjkGrid } from './text/cjkGrid.js';
import { directionOf, localeScript, presentTag, resolveNumerals } from '../hyphenation/locale.js';
import { configFingerprint } from '../util/stableHash.js';
import { forgetFlowColorValues } from './sections/partPalette.js';
import { createBoundingBox, type BoundingBox, type ResolvedConfig } from '../vdt.js';
import { normalizeFrameLooks, resolveLabelStyles, stripPageTemplatesDefaults } from '../composed/templates.js';
import type { FrameLookEntry } from '../composed/types.js';
import { resolveTypographyConfig } from '../defaults/text/typography.js';
import { chapterTextLanguage } from '../defaults/chapterLanguage.js';
import { withFontVariations } from '../fonts/variationFamilies.js';

// Resolved configs are never mutated (derived variants spread them), so
// one resolution per config object serves every pass of a build and every
// chapter counted against the same config on the main thread. A raw
// config may be changed in place by its host, though (#629): each
// resolution keeps the config's text as it was (`configFingerprint`), and
// every build compares it first (`validateConfigCache`), dropping the
// resolution when it no longer matches.
const resolvedByConfig = new WeakMap<PostextConfig, ResolvedConfig>();
const fingerprints = new WeakMap<PostextConfig, string>();
let resolvedDefault: ResolvedConfig | null = null;

export function resolveAllConfig(rawConfig?: PostextConfig): ResolvedConfig {
  if (!rawConfig) {
    if (!resolvedDefault) resolvedDefault = resolveAllConfigUncached(undefined);
    return resolvedDefault;
  }
  const hit = resolvedByConfig.get(rawConfig);
  if (hit) return hit;
  if (!fingerprints.has(rawConfig)) {
    const fingerprint = configFingerprint(rawConfig);
    if (fingerprint !== undefined) fingerprints.set(rawConfig, fingerprint);
  }
  const resolved = resolveAllConfigUncached(rawConfig);
  resolvedByConfig.set(rawConfig, resolved);
  return resolved;
}

/**
 * Forget what the engine derived from `config` (its resolution, the part
 * palette's colour values): the next build resolves it again. For hosts
 * that change a config object in place on purpose; builds also notice a
 * change on their own (see {@link validateConfigCache}).
 */
export function invalidateConfig(config: PostextConfig): void {
  resolvedByConfig.delete(config);
  fingerprints.delete(config);
  forgetFlowColorValues(config);
}

/** The text of `config` as the last build or resolution read it. */
export function knownConfigFingerprint(config: PostextConfig): string | undefined {
  return fingerprints.get(config);
}

/**
 * Check, once per build, that `config` still reads as it did when it was
 * resolved; if it was changed in place since, drop the cached resolution
 * (and the part palette memo) so the build sees the change. Costs one
 * `JSON.stringify` of the config.
 */
export function validateConfigCache(config: PostextConfig | undefined): void {
  if (!config || held.has(config)) return;
  const fingerprint = configFingerprint(config);
  if (fingerprint === undefined) return;
  const known = fingerprints.get(config);
  if (known === fingerprint) return;
  if (known !== undefined) invalidateConfig(config);
  fingerprints.set(config, fingerprint);
}

const held = new WeakSet<PostextConfig>();

/**
 * Tell the engine nothing changes `config` in place: the builds that take
 * it no longer read it whole to compare it (`validateConfigCache`, a
 * tenth of a millisecond or two on every key of a chapter being written,
 * #1824). The layout worker does for the settings it holds, which it read
 * from a message and keeps to itself. `invalidateConfig` does not undo it.
 */
export function holdConfig(config: PostextConfig): void {
  validateConfigCache(config);
  held.add(config);
}

/** `dieCuts` resolved, as a spread: nothing when it cuts nothing. */
function dieCutsOf(dieCuts: PostextConfig['dieCuts']): { dieCuts?: ResolvedDieCutsConfig } {
  if (!dieCuts) return {};
  const resolved = resolveDieCutsConfig(dieCuts);
  return hasDieCuts(resolved) ? { dieCuts: resolved } : {};
}

function resolveAllConfigUncached(givenConfig?: PostextConfig): ResolvedConfig {
  // Spot colours keep a screen hex each: a print render finds a colour's
  // ink by the hex the layout paints.
  // `{var.name}` in the configuration's texts (#1960).
  // Families set from a variable font at chosen axes (#2015) are written
  // as variation families before any section reads a family.
  // A list given as something else (#2427) is dropped before any section
  // iterates it; `collectConfigWarnings` reports it.
  const shaped = givenConfig ? checkConfigShapes(givenConfig).config : givenConfig;
  const rawConfig = separatePrintColors(fillConfigVariables(withFontVariations(shaped)));
  // The character grid (`cjk.grid`) sets the margins and the gutter before
  // anything reads them (see `cjkGrid.ts`).
  const config = applyCjkGrid(applyPaletteToConfig(rawConfig));
  // The break rules follow the document's defaults (#717) before any
  // other section reads the body text (paragraph styles, parts and
  // heading styles are resolved from it).
  // A chapter style's own language (#2012): its quotes and word ties
  // follow it, as its hyphenation does.
  const chapterLanguage = chapterTextLanguage(givenConfig);
  const bodyText = defaultBreakRules(resolveBodyTextConfig(config?.bodyText, config?.locale, chapterLanguage), config);
  // The document language as `resolvedLocale` reads it: the script of the
  // numeral tokens 一 and 壹 in list and page formats follows it, as it does
  // in heading templates and `:::numbering`, and so does the `cjk` region.
  const documentLocale = documentLocaleOf(config?.locale, bodyText.hyphenation);
  const layout = resolveLayoutConfig(config?.layout);
  const direction = resolveDirection(config?.direction, documentLocale);
  const headings = defaultBalancing(resolveHeadingsConfig(config?.headings), config);
  const unorderedLists = resolveUnorderedListsConfig(config?.unorderedLists, bodyText);
  const orderedLists = resolveOrderedListsConfig(config?.orderedLists, bodyText, documentLocale);
  // A comic book (a config with a `comics` section) read right to left is
  // bound on the right when the binding is Auto: a manga, and a Japanese or
  // Traditional Chinese edition of a Western comic. The section, not the
  // `:::page` blocks of one chapter, decides it, so every chapter of a book
  // is bound the same way.
  const comicDirection = config?.comics
    ? comicReadingDirection(config.comics, { locale: documentLocale, direction, writingMode: layout.writingMode })
    : undefined;
  const page = resolvePageConfig(config?.page, documentLocale, layout.writingMode, direction, comicDirection);
  // The digits of the generated numbers, from the document language unless
  // the config names them; kept only when they are not the European ones,
  // so a Latin document resolves exactly as before.
  const numerals = resolveNumerals(config?.numerals, documentLocale);
  const markStyles = resolveMarkStylesConfig(config?.markStyles);
  // A review of every version (#1983) marks text with boxes, chips and
  // bands of its own, after the book's styles.
  const review = config?.conditions?.review === true ? reviewStyles(config.conditions.axes ?? {}) : undefined;
  const captionStyle = resolveCaptionStyleConfig(config?.captionStyle, bodyText, documentLocale);
  const resolved: ResolvedConfig = {
    page,
    layout,
    bodyText,
    headings,
    tableStyle: resolveTableStyleConfig(config?.tableStyle, bodyText, config?.locale),
    tableStyles: resolveTableStylesConfig(config?.tableStyles, config?.tableStyle, bodyText, config?.locale),
    captionStyle,
    diagramStyle: resolveDiagramStyleConfig(config?.diagramStyle),
    scoreStyle: resolveScoreStyleConfig(config?.scoreStyle, bodyText),
    scoreStyles: resolveScoreStylesConfig(config?.scoreStyles, config?.scoreStyle, bodyText),
    videoStyle: resolveVideoStyleConfig(config?.videoStyle),
    paragraphStyles: resolveParagraphStylesConfig(config?.paragraphStyles, bodyText),
    calloutStyles: [...resolveCalloutStylesConfig(config?.calloutStyles, bodyText, headings, unorderedLists, config?.locale), ...(review ? resolveCalloutStylesConfig(review.calloutStyles, bodyText, headings, unorderedLists, config?.locale) : [])],
    chipStyles: [...resolveChipStylesConfig(config?.chipStyles), ...(review ? resolveChipStylesConfig(review.chipStyles) : [])],
    markStyles: [...markStyles, ...(review ? resolveMarkStylesConfig(review.markStyles) : [])],
    characterStyles: resolveCharacterStylesConfig(config?.characterStyles, new Set(markStyles.map((s) => s.id))),
    unorderedLists,
    orderedLists,
    math: resolveMathConfig(config?.math),
    header: resolveHeaderFooterConfig(config?.header, 'header'),
    footer: resolveHeaderFooterConfig(config?.footer, 'footer'),
    parts: resolvePartsConfig(config?.parts, page, bodyText, unorderedLists, orderedLists),
    headingStyles: resolveHeadingStylesConfig(config?.headingStyles, page, bodyText, unorderedLists, orderedLists, layout),
    toc: resolveTocConfig(config?.toc, bodyText, config?.locale),
    index: resolveIndexConfig(config?.index, bodyText, documentLocale),
    footnotes: resolveFootnotesConfig(config?.footnotes, documentLocale, layout.writingMode),
    crossRefs: resolveCrossRefsConfig(config?.crossRefs, documentLocale),
    citations: resolveCitationsConfig(config?.citations),
    // Only a config that names a symbol font carries it (#1460): every
    // other one resolves (and hashes) as before.
    ...(config?.symbolFont?.trim() ? { symbolFont: config.symbolFont.trim() } : {}),
    // Only a config that prints its links or styles them carries them: every
    // other one resolves (and hashes) as it did before #1302.
    ...(config?.links?.print === 'inline' || config?.links?.print === 'notes' || config?.links?.style ? { links: resolveLinksConfig(config.links) } : {}),
    // Only a config that turns GitHub-flavoured Markdown (#1950), MathML
    // (#2105) or trailing-space breaks (#2431) off, or floats its untitled
    // figures (#2431), carries it.
    ...withMarkdown(config?.markdown),
    ...(config?.diagrams || config?.diagramThemes?.length ? { diagrams: resolveDiagramsConfig(config.diagrams, config.diagramThemes) } : {}),
    ...(hasConditions(config?.conditions, config?.variables) ? { conditions: resolveConditionsConfig(config?.conditions, config?.variables, config?.locale) } : {}),
    ...(config?.glossary ? { glossary: resolveGlossaryConfig(config.glossary) } : {}),
    // Only a config whose quotes change carries them (#1965).
    ...withTypography(resolveTypographyConfig(config?.typography, chapterLanguage ?? documentLocale)),
    cjk: resolveCjkConfig(config?.cjk, documentLocale),
    ...(config?.locale ? { locale: config.locale } : {}),
    // Only a right-to-left document carries it: a left-to-right one
    // resolves (and hashes) as it did before directions existed.
    ...(direction === 'rtl' ? { direction } : {}),
    ...(numerals !== 'latn' ? { numerals } : {}),
    // The caption style of each resource type that sets its own (#1550),
    // over the document's: what the reflowable EPUB styles a type's
    // captions with (the layout merges `ResourceType.captionStyle` where
    // it sets a caption). Only a config whose types set one carries it.
    ...typeCaptionStylesOf(config?.resourceTypes, captionStyle, rawConfig?.colorPalette, page),
    // Kept for per-resource-type caption overrides, which resolve their
    // palette colours at layout time (see `mergeCaptionStyle`). A copy: the
    // result is cached against the config object, so a palette the caller
    // changes in place must not reach the colours resolved at layout time
    // (swatches, cell fills) while the ones resolved here keep the old
    // values (EF-175).
    ...(rawConfig?.colorPalette && rawConfig.colorPalette.length > 0
      ? { colorPalette: rawConfig.colorPalette.map((e) => ({ ...e, value: { ...e.value } })) }
      : {}),
    // Not used by layout: carried in the VDT for the PDF backend.
    ...(config?.pdfGeneration ? { pdfGeneration: resolvePdfGenerationConfig(config.pdfGeneration) } : {}),
    // Not used by layout: carried for postext-epub (#1882).
    ...(config?.epubGeneration ? { epubGeneration: resolveEpubGenerationConfig(config.epubGeneration) } : {}),
    // Print production (PDF/X, profile, black, preflight): postext-pdf and
    // the preflight read it, layout does not.
    ...(config?.print ? { print: resolvePrintConfig(config.print) } : {}),
    // The contrast check's settings: `contrastDocument` reads them.
    ...(config?.contrast ? { contrast: resolveContrastConfig(config.contrast) } : {}),
    // The checks of the configuration itself (#849): `collectConfigWarnings`
    // reads them from the raw config; carried for hosts that show them.
    ...(config?.checks ? { checks: resolveChecksConfig(config.checks) } : {}),
    // Not used by layout either: the Folio 3D viewer reads it, with the
    // binding of the book's first print version under it (#1668).
    ...withFolio(config ? folioOfBook(config) : undefined, page.sizePreset),
    // Die-cuts (#1565): only a config that cuts something carries them, so
    // every other one resolves (and hashes) as before.
    ...dieCutsOf(config?.dieCuts),
    // Exercise styles and settings (#1226): only a config that sets them
    // carries them; the defaults come from `exerciseSettingsFor`.
    // A version whose `audience` is `teacher` is a teacher's edition (#1960).
    ...(config?.exerciseStyles || config?.exercises || audienceOf(config) === 'teacher'
      ? { exerciseSettings: { styles: resolveExerciseStylesConfig(config!.exerciseStyles, documentLocale, config!.colorPalette), exercises: resolveExercisesConfig(config!.exercises, documentLocale, audienceOf(config)) } }
      : {}),
    // Line numbers (#621): only a config that sets the section carries
    // it, so a document without them resolves (and hashes) as before.
    ...(config?.lineNumbers ? { lineNumbers: resolveLineNumbersConfig(config.lineNumbers, bodyText) } : {}),
    // Code listings (#624): only a config that sets the section carries
    // it, so a document without one resolves (and hashes) as before; the
    // layout reads the defaults then (`resolvedCodeStyle`).
    ...(config?.codeStyle ? { codeStyle: resolveCodeStyleConfig(config.codeStyle, bodyText) } : {}),
    // Comic pages: only a config that sets the section carries it (a
    // `:::page` without one reads the defaults, `resolvedComics`).
    ...(config?.comics ? { comics: resolveComicsConfig(config.comics, documentLocale) } : {}),
    // Composed pages (#853): only a config that sets templates or label
    // styles carries them, so a document without resolves (and hashes) as
    // before. The templates are kept as written, as a copy of their own
    // (`resolvePageTemplate` memoises per list): each page resolves its
    // template with the variant of its side.
    ...(Array.isArray(config?.pageTemplates) && config.pageTemplates.length > 0
      ? { pageTemplates: stripPageTemplatesDefaults(config.pageTemplates) }
      : {}),
    ...(Array.isArray(config?.labelStyles) && config.labelStyles.length > 0
      ? { labelStyles: resolveLabelStyles(config.labelStyles) }
      : {}),
    // Named frame looks (#1089): only a config that sets some carries them.
    ...frameLooksOf(config?.frameLooks),
    // A host's leaf for composed pages (#1045): only a host that sets it.
    ...(config?.composedViewerLeaf ? { composedViewerLeaf: resolveComposedViewerLeaf(config.composedViewerLeaf) } : {}),
  };
  return applyPaletteToResolvedConfig(resolved, rawConfig?.colorPalette);
}

/** `{ resourceTypeCaptionStyles }` when a resource type sets keys of its
 *  own caption style (`ResourceType.captionStyle`), merged over the
 *  document's as the layout merges them; `{}` otherwise. */
function typeCaptionStylesOf(
  types: PostextConfig['resourceTypes'],
  base: ResolvedConfig['captionStyle'],
  palette: PostextConfig['colorPalette'],
  page: ResolvedConfig['page'],
): { resourceTypeCaptionStyles?: Record<string, ResolvedConfig['captionStyle']> } {
  const own = (types ?? []).filter((t) => typeof t?.id === 'string' && t.captionStyle && Object.keys(t.captionStyle).length > 0);
  if (own.length === 0) return {};
  const paper = tintPaperOf(page);
  return { resourceTypeCaptionStyles: Object.fromEntries(own.map((t) => [t.id, mergeCaptionStyle(base, t.captionStyle, palette, paper)])) };
}

/** `{ frameLooks }` when the config names a look the engine can use. */
function frameLooksOf(raw: unknown): { frameLooks?: FrameLookEntry[] } {
  const frameLooks = normalizeFrameLooks(raw);
  return frameLooks ? { frameLooks } : {};
}

/** `composedViewerLeaf` with its unset margins at zero. */
function resolveComposedViewerLeaf(leaf: NonNullable<PostextConfig['composedViewerLeaf']>): NonNullable<ResolvedConfig['composedViewerLeaf']> {
  const zero = { value: 0, unit: 'mm' as const };
  const m = leaf.margins ?? {};
  return {
    width: leaf.width,
    height: leaf.height,
    margins: { top: m.top ?? zero, bottom: m.bottom ?? zero, left: m.left ?? zero, right: m.right ?? zero, mirror: m.mirror ?? false },
  };
}

/** The body text with the widow and orphan rules off where the document's
 *  defaults turn them off (a character grid: {@link avoidWidowsByDefault},
 *  {@link avoidOrphansByDefault}) and its config does not set them. */
function defaultBreakRules(
  bodyText: ResolvedConfig['bodyText'],
  config: PostextConfig | undefined,
): ResolvedConfig['bodyText'] {
  const widowsOff = config?.bodyText?.avoidWidows === undefined && bodyText.avoidWidows && !avoidWidowsByDefault(config);
  const orphansOff = config?.bodyText?.avoidOrphans === undefined && bodyText.avoidOrphans && !avoidOrphansByDefault(config);
  if (!widowsOff && !orphansOff) return bodyText;
  return { ...bodyText, ...(widowsOff ? { avoidWidows: false } : {}), ...(orphansOff ? { avoidOrphans: false } : {}) };
}

/** The headings with column balancing off when the document's default
 *  turns it off ({@link balancingOnByDefault}) and its config does not
 *  turn it on itself. */
function defaultBalancing(
  headings: ResolvedConfig['headings'],
  config: PostextConfig | undefined,
): ResolvedConfig['headings'] {
  if (config?.headings?.balancing?.enabled !== undefined || !headings.balancing.enabled || balancingOnByDefault(config)) return headings;
  return { ...headings, balancing: { ...headings.balancing, enabled: false } };
}

/** The base direction of a document: `direction` as written when it is
 *  `'ltr'` or `'rtl'`; otherwise (`'auto'`, unset, or a value the engine
 *  does not know, which `collectConfigWarnings` reports) the direction of
 *  the document language's script (`directionOf`). */
export function resolveDirection(direction: unknown, documentLocale: string): 'ltr' | 'rtl' {
  if (direction === 'ltr' || direction === 'rtl') return direction;
  return directionOf(documentLocale);
}

/** The resolved base direction of a document (see
 *  `ResolvedConfig.direction`). */
export function resolvedDirection(resolved: ResolvedConfig): 'ltr' | 'rtl' {
  return resolved.direction === 'rtl' ? 'rtl' : 'ltr';
}

/** Whether the document is set right to left in the Arabic script (Arabic,
 *  Persian, Urdu…, `ar`, `fa`, `ur`, `ps`, `ug`, also in Nastaliq): there a
 *  European number with no letter before it reads as an Arabic number
 *  (`BidiOptions.arabicNumbers`, #665), so a Maghreb edition orders `3-1`
 *  as a Mashriq one orders `٣-١`. A Hebrew document is not one. */
export function arabicNumbersOf(resolved: ResolvedConfig): boolean {
  if (resolved.direction !== 'rtl') return false;
  const script = localeScript(resolvedLocale(resolved));
  return script === 'Arab' || script === 'Aran';
}

/** The document language: `locale`, else the hyphenation locale as written
 *  (which the Sandbox fills from the app language) — the same rule the table
 *  continuation strings and `documentLocale` follow; a blank tag counts as
 *  unset. */
export function resolvedLocale(resolved: ResolvedConfig): string {
  return documentLocaleOf(resolved.locale, resolved.bodyText.hyphenation);
}

/** The digit system of the document's generated numbers (see
 *  `PostextConfig.numerals`): `'latn'` unless the config or its language
 *  says otherwise. */
export function documentNumerals(resolved: ResolvedConfig): DigitSystem {
  return resolved.numerals ?? 'latn';
}

function documentLocaleOf(locale: string | undefined, h: ResolvedConfig['bodyText']['hyphenation']): string {
  return presentTag(locale) ?? presentTag(h.tag) ?? presentTag(h.locale) ?? 'en-us';
}

/** Index heading-level configs by level so per-block lookups in the
 *  placement loop are O(1) instead of a linear `.find()`. */
export function buildHeadingLevelMap(
  resolved: ResolvedConfig,
): Map<number, ResolvedHeadingLevelConfig> {
  const map = new Map<number, ResolvedHeadingLevelConfig>();
  for (const lvl of resolved.headings.levels) map.set(lvl.level, lvl);
  return map;
}

export function computeBaselineGrid(resolved: ResolvedConfig): number {
  const dpi = resolved.page.dpi;
  const bodyFontSizePx = dimensionToPx(resolved.bodyText.fontSize, dpi);
  const lineHeightDim = resolved.bodyText.lineHeight;

  // em/rem: multiplier of font size; pt/px/cm/etc: absolute
  if (lineHeightDim.unit === 'em' || lineHeightDim.unit === 'rem') {
    return bodyFontSizePx * lineHeightDim.value;
  }
  return dimensionToPx(lineHeightDim, dpi, bodyFontSizePx);
}

/** Whether the side column of a `oneAndHalf` layout sits at the left edge
 *  of the content area on this page. `'outer'` / `'inner'` follow the page
 *  only when the margins are mirrored: `mirrored` is whether this page
 *  swaps them (`pageMirrored`: a verso of a left-bound book, a recto of a
 *  right-bound one), whose outer edge is its left; otherwise they are
 *  `'right'` / `'left'`. In a vertical flow the side column is a tier: the
 *  flow's left is the sheet's top, and `'outer'` / `'inner'` are
 *  `'right'` / `'left'` there (a tier has no outer edge). */
export function sideColumnOnLeft(resolved: ResolvedConfig, mirrored: boolean): boolean {
  const side = resolved.layout.sideColumnSide;
  if (resolved.layout.writingMode === 'vertical-rl') mirrored = false;
  if (side === 'left') return true;
  if (side === 'right') return false;
  if (side === 'outer') return mirrored;
  return !mirrored; // inner
}

/** Least share of the content width, in percent, that each column of a
 *  `oneAndHalf` layout keeps (see {@link sideColumnPercentUsed}). */
export const SIDE_COLUMN_MIN_SHARE = 1;

/** The side-column width a `oneAndHalf` page is cut with, in percent of
 *  the content width (`contentWidthPx`, with a `gutterPx` gutter). The
 *  value is used as written — a numeric string reads as its number —
 *  while both columns keep at least {@link SIDE_COLUMN_MIN_SHARE} % of the
 *  content width. One that would leave either column narrower (a side
 *  column at or below 0, or one so wide that the main column vanishes
 *  behind the gutter) is clamped to the nearest value that keeps it, and a
 *  value that is not a number takes the default. `collectConfigWarnings`
 *  reports each value this changes. */
export function sideColumnPercentUsed(value: number, contentWidthPx: number, gutterPx: number): number {
  const percent = Number(value);
  if (!Number.isFinite(percent)) return DEFAULT_LAYOUT_CONFIG.sideColumnPercent;
  const gutterShare = contentWidthPx > 0 ? (gutterPx / contentWidthPx) * 100 : 0;
  const max = 100 - gutterShare - SIDE_COLUMN_MIN_SHARE;
  return Math.max(SIDE_COLUMN_MIN_SHARE, Math.min(max, percent));
}

/** Column boxes of a page in reading order. For a `oneAndHalf` layout the
 *  main column comes first and the side column second whatever their
 *  geometric order: a float-only side column (`sideColumnRole: 'floats'`)
 *  is not part of the flow, and a text side column at the left still reads
 *  after the main column (a marginal column). `mirrored` (the page swaps
 *  its mirrored margins, see `pageMirrored`) decides the side of an
 *  `'outer'` / `'inner'` side column. */
export function computeColumnBboxes(
  contentArea: BoundingBox,
  resolved: ResolvedConfig,
  mirrored = false,
): BoundingBox[] {
  const { layoutType, gutterWidth, sideColumnPercent } = resolved.layout;
  const dpi = resolved.page.dpi;

  if (layoutType === 'single') {
    return [createBoundingBox(contentArea.x, contentArea.y, contentArea.width, contentArea.height)];
  }

  const gutterPx = dimensionToPx(gutterWidth, dpi);

  if (layoutType === 'double' || layoutType === 'multiple') {
    const n = layoutType === 'double' ? 2 : columnCountUsed(resolved.layout.columnCount);
    const colWidth = (contentArea.width - (n - 1) * gutterPx) / n;
    return Array.from({ length: n }, (_, i) =>
      createBoundingBox(contentArea.x + i * (colWidth + gutterPx), contentArea.y, colWidth, contentArea.height),
    );
  }

  // oneAndHalf
  const sidePercent = sideColumnPercentUsed(sideColumnPercent, contentArea.width, gutterPx);
  const sideWidth = contentArea.width * (sidePercent / 100);
  const mainWidth = contentArea.width - sideWidth - gutterPx;
  if (sideColumnOnLeft(resolved, mirrored)) {
    return [
      createBoundingBox(contentArea.x + sideWidth + gutterPx, contentArea.y, mainWidth, contentArea.height),
      createBoundingBox(contentArea.x, contentArea.y, sideWidth, contentArea.height),
    ];
  }
  return [
    createBoundingBox(contentArea.x, contentArea.y, mainWidth, contentArea.height),
    createBoundingBox(contentArea.x + mainWidth + gutterPx, contentArea.y, sideWidth, contentArea.height),
  ];
}

/** Whether the layout carries a float-only side column (a `oneAndHalf`
 *  layout with `sideColumnRole: 'floats'`). */
export function hasFloatSideColumn(resolved: ResolvedConfig): boolean {
  return resolved.layout.layoutType === 'oneAndHalf' && resolved.layout.sideColumnRole === 'floats';
}

/** The resolved `folio` of a config that sets any, or whose print version
 *  binds the 3D book. */
function withFolio(folio: PostextConfig['folio'], sizePreset: Parameters<typeof resolveFolioConfig>[1]): { folio?: ReturnType<typeof resolveFolioConfig> } {
  return folio ? { folio: resolveFolioConfig(folio, sizePreset) } : {};
}

/** `{ typography }` when there is one to carry. */
function withTypography(typography: ResolvedConfig['typography']): Pick<ResolvedConfig, 'typography'> {
  return typography ? { typography } : {};
}

/** `{ markdown }` when the config reads its Markdown otherwise than by
 *  default (see `ResolvedConfig.markdown`). */
function withMarkdown(markdown: PostextConfig['markdown']): Pick<ResolvedConfig, 'markdown'> {
  if (!markdown) return {};
  const place = markdown.figurePlacement;
  const out: NonNullable<ResolvedConfig['markdown']> = {
    ...(markdown.compat === 'none' ? { compat: 'none' as const } : {}),
    ...(markdown.mathml === false ? { mathml: false as const } : {}),
    ...(markdown.trailingSpaceBreaks === false ? { trailingSpaceBreaks: false as const } : {}),
    ...(place === 'auto' || place === 'top' || place === 'bottom' ? { figurePlacement: place } : {}),
  };
  return Object.keys(out).length > 0 ? { markdown: out } : {};
}
