// Collections of the config written as something else (#2427): a JSON file
// written by hand or by an agent that gives `diagrams.classes` as an object
// map (`{ "neutral": { … } }`) instead of a list of `{ id, … }`. Every
// resolver iterates these lists, so one such value used to stop the build
// with `{} is not iterable` and no path. The value is dropped, as an
// unknown key is, and reported (`configTypeMismatch`) with its path.
import type { PostextConfig } from '../types.js';

type ArrayKeys<T> = { [K in keyof T]-?: NonNullable<T[K]> extends readonly unknown[] ? K : never }[keyof T];

// Every list of the config's top level: a key added to the config as a
// list fails to compile until it is listed here.
const TOP_LISTS = {
  tableStyles: true, scoreStyles: true, diagramThemes: true, paragraphStyles: true, calloutStyles: true, exerciseStyles: true,
  chipStyles: true, characterStyles: true, markStyles: true, headingStyles: true, pageTemplates: true, chapterStyles: true,
  labelStyles: true, frameLooks: true, colorPalette: true, customFonts: true, fontVariations: true, resourceTypes: true,
} satisfies Record<ArrayKeys<PostextConfig>, true>;

/** Lists one level down: `section.key`. */
const NESTED_LISTS: readonly (readonly [keyof PostextConfig, string])[] = [
  ['diagrams', 'inputs'], ['diagrams', 'classes'], ['headings', 'levels'], ['toc', 'levels'],
  ['unorderedLists', 'levels'], ['orderedLists', 'levels'], ['comics', 'panelStyles'], ['comics', 'balloonStyles'], ['comics', 'cast'],
];

const isRecord = (v: unknown): v is Record<string, unknown> => typeof v === 'object' && v !== null && !Array.isArray(v);
const typeName = (v: unknown): string => (v === null ? 'null' : Array.isArray(v) ? 'array' : typeof v);

/** A list given as something else. */
export interface MisshapenList {
  /** Where, as the config checks write it: `diagrams.classes`. */
  path: string;
  /** What was given: `object`, `string`, `number`, `boolean`, `null`. */
  found: string;
}

/** Drop the lists of one config object (the book's, or the HTML viewer's
 *  overrides) given as something else; the same object when none is. */
function fixLevel(config: Record<string, unknown>, prefix: string, found: MisshapenList[]): Record<string, unknown> {
  let out = config;
  const own = () => (out === config ? (out = { ...config }) : out);
  for (const key of Object.keys(TOP_LISTS)) {
    const v = config[key];
    if (v === undefined || Array.isArray(v)) continue;
    found.push({ path: `${prefix}${key}`, found: typeName(v) });
    delete own()[key];
  }
  for (const [section, key] of NESTED_LISTS) {
    const s = config[section];
    if (!isRecord(s) || s[key] === undefined || Array.isArray(s[key])) continue;
    found.push({ path: `${prefix}${section}.${key}`, found: typeName(s[key]) });
    const copy = { ...s };
    delete copy[key];
    own()[section] = copy;
  }
  // A diagram theme's own classes.
  const themes = (out as { diagramThemes?: unknown }).diagramThemes;
  if (Array.isArray(themes) && themes.some((t) => isRecord(t) && t.classes !== undefined && !Array.isArray(t.classes))) {
    own().diagramThemes = themes.map((t: unknown, i) => {
      if (!isRecord(t) || t.classes === undefined || Array.isArray(t.classes)) return t;
      found.push({ path: `${prefix}diagramThemes[${i}].classes`, found: typeName(t.classes) });
      const copy = { ...t };
      delete copy.classes;
      return copy;
    });
  }
  return out;
}

/** The config with every list given as something else dropped, and those
 *  lists. The same config object when all are lists (or unset). */
export function checkConfigShapes(config: PostextConfig): { config: PostextConfig; misshapen: MisshapenList[] } {
  const found: MisshapenList[] = [];
  let out = fixLevel(config as unknown as Record<string, unknown>, '', found);
  const viewer = out.htmlViewer;
  if (isRecord(viewer) && isRecord(viewer.overrides)) {
    const overrides = fixLevel(viewer.overrides, 'htmlViewer.overrides.', found);
    if (overrides !== viewer.overrides) {
      if (out === (config as unknown)) out = { ...out };
      out.htmlViewer = { ...viewer, overrides };
    }
  }
  return { config: out as unknown as PostextConfig, misshapen: found };
}
