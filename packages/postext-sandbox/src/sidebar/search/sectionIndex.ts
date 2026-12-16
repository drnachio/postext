// Which Design-panel sections can hold a settings-search hit, decided
// without rendering them. Pure.
//
// Each section's text is its title, the labels its component tree reads
// (`SECTION_SEARCH_KEYS`, generated from the source) in the viewer's
// language, and the words its rows take from the book itself: names and
// values in its slice of the config, palette names, font families, units,
// resource ids. A section is a candidate when every query word starts a word
// of that text — a superset of the rows that will match, so mounting only
// the candidates never loses a result (`sectionSearchIndex.test.ts` checks
// that against rendered sections).

import { LOCALE_TAGS, STYLE_CATALOG } from 'postext-citeproc/catalog';
import type { PostextConfig, Resource } from 'postext';
import { DEFAULT_CHARACTER_STYLES, DESIGN_BLEND_MODES, OUTPUT_PROFILES, PAGE_SIZE_PRESETS } from 'postext';
import {
  DEFAULT_BALLOON_STYLES,
  DEFAULT_BODY_TEXT_CONFIG,
  DEFAULT_CALLOUT_STYLES,
  DEFAULT_CHIP_STYLES,
  DEFAULT_EXERCISE_STYLES,
  DEFAULT_MARK_STYLES,
  DEFAULT_FOOTER_SLOT,
  DEFAULT_HEADER_SLOT,
  DEFAULT_HEADING_STYLES,
  DEFAULT_PARAGRAPH_STYLES,
  DEFAULT_PARTS_CONFIG,
  DEFAULT_TOC_CONFIG,
  defaultComicFont,
  defaultComicSfxFont,
  exerciseWords,
  DIAGRAM_THEME_IDS,
  MERMAID_THEME_NAMES,
  effectiveResourceTypes,
} from 'postext';
import type { SandboxLabels } from '../../types/labels.js';
import {
  SETTINGS_GROUPS,
  SETTINGS_SECTIONS,
  type SettingsGroupId,
  type SettingsSectionEntry,
  type SettingsSectionId,
} from '../sections/registry.js';
import { sectionHasOverrides } from '../sections/sectionOverrides.js';
import { SECTION_SEARCH_KEYS, type SearchWordSource } from './sectionSearchIndex.generated.js';
import { matchesTokens, normalizeText } from './normalize.js';

export interface SectionSearchText {
  id: SettingsSectionId;
  /** The section shows colour values (a hex word never rules it out). */
  colors: boolean;
  /** Normalized section title. */
  title: string;
  /** Normalized label strings, one per key (for ranking). */
  labels: readonly string[];
  /** Every word the section's rows may show, normalized, one string. */
  all: string;
}

/** Colour formats a colour field can display besides the value itself. */
const COLOR_WORDS = ['transparent', 'hex', 'rgb', 'cmyk', 'hsl'];
const DIMENSION_UNITS = ['cm', 'mm', 'in', 'pt', 'px', 'em', 'rem'];

/** What a section shows while its config key is unset: the built-in
 *  styles and slots (names, ids, colours). */
const DEFAULT_SLICES: Partial<Record<keyof PostextConfig, unknown>> = {
  calloutStyles: DEFAULT_CALLOUT_STYLES,
  chipStyles: DEFAULT_CHIP_STYLES,
  characterStyles: DEFAULT_CHARACTER_STYLES,
  markStyles: DEFAULT_MARK_STYLES,
  exerciseStyles: DEFAULT_EXERCISE_STYLES,
  paragraphStyles: DEFAULT_PARAGRAPH_STYLES,
  headingStyles: DEFAULT_HEADING_STYLES,
  toc: DEFAULT_TOC_CONFIG,
  parts: DEFAULT_PARTS_CONFIG,
  header: DEFAULT_HEADER_SLOT,
  footer: DEFAULT_FOOTER_SLOT,
  // The built-in balloon styles are always listed (ids and names).
  comics: { balloonStyles: DEFAULT_BALLOON_STYLES },
};

/** The faces the comics sections show while unset: they follow the
 *  document language. */
const COMIC_DEFAULT_FONTS = ['en', 'ja', 'zh-Hans', 'zh-Hant', 'ar'].flatMap((l) => [defaultComicFont(l), defaultComicSfxFont(l)]);

/** The languages the exercise words are written in. */
const EXERCISE_LANGUAGES = ['en', 'es', 'ca', 'fr', 'de', 'it', 'pt', 'zh', 'ja', 'ar'];

/** A query word with a digit (a level number, a size, a colour's
 *  components) is not indexed: it never rules a section out. */
function isIndexedToken(token: string): boolean {
  return !/\d/.test(token);
}

/** Could be part of a hex colour a colour field displays (`ffffff`). */
const HEX_WORD = /^[0-9a-f]+$/;

function collectStrings(value: unknown, out: string[], depth = 0): void {
  if (depth > 12 || value === null || value === undefined) return;
  if (typeof value === 'string') out.push(value);
  else if (Array.isArray(value)) for (const v of value) collectStrings(v, out, depth + 1);
  else if (typeof value === 'object') for (const v of Object.values(value)) collectStrings(v, out, depth + 1);
}

function collectFontFamilies(value: unknown, out: Set<string>, depth = 0): void {
  if (depth > 12 || value === null || typeof value !== 'object') return;
  if (Array.isArray(value)) {
    for (const v of value) collectFontFamilies(v, out, depth + 1);
    return;
  }
  for (const [k, v] of Object.entries(value)) {
    if (k === 'fontFamily' && typeof v === 'string') out.add(v);
    else collectFontFamilies(v, out, depth + 1);
  }
}

const labelTextCache = new WeakMap<SandboxLabels, Map<SettingsSectionId, { title: string; labels: string[] }>>();

function sectionLabelText(labels: SandboxLabels, entry: SettingsSectionEntry): { title: string; labels: string[] } {
  let byId = labelTextCache.get(labels);
  if (!byId) {
    byId = new Map();
    labelTextCache.set(labels, byId);
  }
  let text = byId.get(entry.id);
  if (!text) {
    const record = labels as unknown as Record<string, unknown>;
    const strings: string[] = [];
    for (const key of SECTION_SEARCH_KEYS[entry.id].keys) {
      const value = record[key];
      if (typeof value === 'string' && value.length > 0) strings.push(normalizeText(value));
    }
    text = { title: normalizeText(String(record[entry.labelKey] ?? '')), labels: strings };
    byId.set(entry.id, text);
  }
  return text;
}

/** The inks of the config's spot colours (`PANTONE 871 C`): a colour row
 *  shows its ink's name. */
function spotInkNames(config: PostextConfig): string[] {
  const names = new Set<string>();
  const seen = new Set<object>();
  const walk = (v: unknown): void => {
    if (!v || typeof v !== 'object' || seen.has(v)) return;
    seen.add(v);
    const spot = (v as { spot?: { name?: unknown } }).spot;
    if (spot && typeof spot.name === 'string') names.add(spot.name);
    for (const x of Array.isArray(v) ? v : Object.values(v)) walk(x);
  };
  walk(config);
  return [...names];
}

function sourceWords(
  source: SearchWordSource,
  config: PostextConfig,
  resources: readonly Resource[],
  fonts: () => string[],
  labels: SandboxLabels,
): string[] {
  switch (source) {
    // The pickers' own help text (shown when a row passes none) is part
    // of what their rows show.
    case 'color':
      return [...COLOR_WORDS, labels.colorFieldHelp, labels.paletteColorFieldHelp, ...(config.colorPalette ?? []).flatMap((e) => [e.name, e.id]), ...spotInkNames(config)];
    case 'paintFill':
      return [
        labels.fillModeSolid,
        labels.fillModeLinear,
        labels.fillModeRadial,
        labels.fillSolidColor,
        labels.gradientAngle,
        labels.gradientRadius,
        labels.gradientStop,
        labels.gradientStopOffset,
        labels.gradientAddStop,
        labels.headerFooterDelete,
      ];
    case 'blendModes':
      return [...DESIGN_BLEND_MODES];
    case 'pageSizePresets':
      return Object.keys(PAGE_SIZE_PRESETS);
    case 'dimension':
      return DIMENSION_UNITS;
    case 'font':
      return [...fonts(), labels.fontFieldHelp];
    case 'resources':
      // Pickers name a resource by its caption and id.
      return resources.flatMap((r) => (r.caption ? [r.id, r.caption] : [r.id]));
    case 'citationStyles':
      // The style picker names each bundled style.
      return [...STYLE_CATALOG.flatMap((s) => [s.title, s.short, s.fields ?? '']), ...LOCALE_TAGS];
    case 'outputProfiles':
      // The profile picker names each catalogue profile, and an uploaded one.
      return [...OUTPUT_PROFILES.map((p) => p.name), ...(config.print?.customProfile ? [config.print.customProfile.name] : [])];
    case 'boxStyles':
      // A picker of the book's box styles (exercise boxes, #1226).
      return (config.calloutStyles ?? DEFAULT_CALLOUT_STYLES).flatMap((s) => [s.id, s.name ?? '']);
    case 'diagramThemes':
      // The diagram theme and resource type pickers (#1958): the built-in
      // themes, Mermaid's by name, the book's own themes and its types.
      return [
        ...DIAGRAM_THEME_IDS,
        'Mermaid',
        ...Object.keys(MERMAID_THEME_NAMES),
        ...(config.diagramThemes ?? []).flatMap((t) => [t.id, t.name ?? '']),
        ...effectiveResourceTypes(config).flatMap((t) => [t.id, t.name ?? '']),
      ];
    case 'paragraphStyles':
      // A picker of the book's paragraph styles (the glossary's, #1961).
      return (config.paragraphStyles ?? DEFAULT_PARAGRAPH_STYLES).flatMap((s) => [s.id, s.name ?? '']);
    case 'exerciseWords':
      // The words exercises print in the document language (the default
      // label, true/false and the solutions heading), in every language.
      return EXERCISE_LANGUAGES.flatMap((l) => {
        const w = exerciseWords(l);
        return [w.exercise, w.solutions, ...w.trueFalse];
      });
  }
}

/** Search text for every section, in registry order. */
export function buildSectionSearchIndex(
  labels: SandboxLabels,
  config: PostextConfig,
  resources: readonly Resource[],
): SectionSearchText[] {
  let fontCache: string[] | null = null;
  const fonts = () => {
    if (!fontCache) {
      const set = new Set<string>([DEFAULT_BODY_TEXT_CONFIG.fontFamily, ...COMIC_DEFAULT_FONTS]);
      collectFontFamilies(DEFAULT_HEADER_SLOT, set);
      collectFontFamilies(config, set);
      fontCache = [...set];
    }
    return fontCache;
  };
  const record = config as unknown as Record<string, unknown>;
  return SETTINGS_SECTIONS.map((entry) => {
    const text = sectionLabelText(labels, entry);
    const { sources, literals } = SECTION_SEARCH_KEYS[entry.id];
    const dynamic: string[] = [...literals];
    for (const key of entry.configKeys) {
      collectStrings(record[key], dynamic);
      collectStrings(DEFAULT_SLICES[key], dynamic);
    }
    for (const source of sources) dynamic.push(...sourceWords(source, config, resources, fonts, labels));
    const all = [text.title, ...text.labels, normalizeText(dynamic.join(' | '))].join(' | ');
    return { id: entry.id, colors: sources.includes('color'), title: text.title, labels: text.labels, all };
  });
}

export interface SearchPlanGroup {
  id: SettingsGroupId;
  sections: SettingsSectionId[];
}

/** How strongly a candidate section matches: its title (3), one of its
 *  labels on its own (2 + a small bonus per matching label), or only
 *  across several of its words (1). */
function score(text: SectionSearchText, tokens: readonly string[]): number {
  if (tokens.length === 0) return 0;
  if (matchesTokens(text.title, tokens)) return 3;
  let hits = 0;
  for (const l of text.labels) if (matchesTokens(l, tokens)) hits++;
  return hits > 0 ? 2 + Math.min(hits, 50) / 100 : 1;
}

/** The sections to mount for a search, grouped, best group first (ties keep
 *  the browsing order; sections keep it inside a group). `overriddenOnly`
 *  keeps the sections that carry overrides. */
export function planSettingsSearch(
  index: readonly SectionSearchText[],
  tokens: readonly string[],
  overriddenOnly: boolean,
  config: PostextConfig,
): SearchPlanGroup[] {
  const indexed = tokens.filter(isIndexedToken);
  const scores = new Map<SettingsSectionId, number>();
  for (const text of index) {
    const required = text.colors ? indexed.filter((t) => !HEX_WORD.test(t)) : indexed;
    if (required.length > 0 && !matchesTokens(text.all, required)) continue;
    if (overriddenOnly && !sectionHasOverrides(config, text.id)) continue;
    scores.set(text.id, score(text, indexed));
  }
  const groups: Array<SearchPlanGroup & { best: number; order: number }> = [];
  SETTINGS_GROUPS.forEach((g, order) => {
    const sections = SETTINGS_SECTIONS.filter((s) => s.group === g.id && scores.has(s.id)).map((s) => s.id);
    if (sections.length === 0) return;
    const best = Math.max(...sections.map((id) => scores.get(id)!));
    groups.push({ id: g.id, sections, best, order });
  });
  groups.sort((a, b) => b.best - a.best || a.order - b.order);
  return groups.map(({ id, sections }) => ({ id, sections }));
}
