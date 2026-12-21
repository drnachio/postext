// The generated tables are checked against the public configuration
// types. Order determines the first suggestion at the same edit distance.
import type { PostextConfig } from '../../types.js';
import type { ConfigWarning } from '../../vdt.js';
import { closestKey } from '../../util/closestKey.js';
import {
  PAGE_KEYS, LAYOUT_KEYS, BODY_TEXT_KEYS, MARKDOWN_KEYS, MATH_KEYS, FOOTNOTES_KEYS, LINKS_KEYS, TABLE_STYLE_KEYS,
  CAPTION_STYLE_KEYS, LAYER_KEYS, DIAGRAMS_KEYS, DIAGRAM_THEME_KEYS, DIAGRAM_FONT_KEYS, DIAGRAM_NODE_KEYS,
  DIAGRAM_EDGE_KEYS, DIAGRAM_GROUP_KEYS, DIAGRAM_NOTE_KEYS, DIAGRAM_SPACING_KEYS, DIAGRAM_PRINT_KEYS, DIAGRAM_GRID_KEYS,
  DIAGRAM_CLASS_KEYS, DIAGRAM_CLASS_NODE_KEYS, DIAGRAM_CLASS_EDGE_KEYS, DIAGRAM_TYPE_KEYS, LAYER_HINTS, CLASS_HINTS,
} from './keyTables.js';
export { TOP_LEVEL_HINTS } from './keyTables.js';

const isRecord = (v: unknown): v is Record<string, unknown> => typeof v === 'object' && v !== null && !Array.isArray(v);

/** The unknown keys of `node` (a plain object): the closest known key, or
 *  the curated hint where the key lives elsewhere. */
function check(out: ConfigWarning[], node: unknown, known: Record<string, true>, path: string, hints: Readonly<Record<string, string>> = {}): void {
  if (!isRecord(node)) return;
  const names = Object.keys(known);
  for (const [key, value] of Object.entries(node)) {
    if (value === undefined || Object.prototype.hasOwnProperty.call(known, key)) continue;
    const suggestion = Object.prototype.hasOwnProperty.call(hints, key) ? hints[key] : closestKey(key, names);
    out.push({ kind: 'unknownConfigKey', path: `${path}.${key}`, value: key, used: '', ...(suggestion ? { suggestion } : {}) });
  }
}

/** A diagram style layer's own parts: font, node, edge, group, note, spacing. */
function checkLayer(out: ConfigWarning[], layer: unknown, path: string): void {
  if (!isRecord(layer)) return;
  check(out, layer.font, DIAGRAM_FONT_KEYS, `${path}.font`);
  check(out, layer.node, DIAGRAM_NODE_KEYS, `${path}.node`);
  check(out, layer.edge, DIAGRAM_EDGE_KEYS, `${path}.edge`);
  check(out, layer.group, DIAGRAM_GROUP_KEYS, `${path}.group`);
  check(out, layer.note, DIAGRAM_NOTE_KEYS, `${path}.note`);
  check(out, layer.spacing, DIAGRAM_SPACING_KEYS, `${path}.spacing`);
}

function checkClasses(out: ConfigWarning[], classes: unknown, path: string): void {
  if (!Array.isArray(classes)) return;
  classes.forEach((c: unknown, i) => {
    const at = `${path}[${i}]`;
    check(out, c, DIAGRAM_CLASS_KEYS, at, CLASS_HINTS);
    if (!isRecord(c)) return;
    check(out, c.node, DIAGRAM_CLASS_NODE_KEYS, `${at}.node`);
    check(out, c.edge, DIAGRAM_CLASS_EDGE_KEYS, `${at}.edge`);
  });
}

function checkTypes(out: ConfigWarning[], types: unknown, path: string): void {
  check(out, types, DIAGRAM_TYPE_KEYS, path);
  if (!isRecord(types)) return;
  for (const [name, layer] of Object.entries(types)) {
    if (!Object.prototype.hasOwnProperty.call(DIAGRAM_TYPE_KEYS, name)) continue;
    check(out, layer, LAYER_KEYS, `${path}.${name}`, LAYER_HINTS);
    checkLayer(out, layer, `${path}.${name}`);
  }
}

/**
 * Keys the diagram settings (`diagrams`, its classes and types, every
 * `diagramThemes` entry) and the plain sections (`page`, `layout`,
 * `bodyText`, `markdown`, `math`, `footnotes`, `links`, `tableStyle`,
 * `captionStyle`) do not have, in the config and in the HTML viewer's
 * overrides.
 */
export function collectSectionKeyWarnings(config: PostextConfig): ConfigWarning[] {
  const out: ConfigWarning[] = [];
  const level = (c: Partial<PostextConfig> | undefined, prefix: string): void => {
    if (!isRecord(c)) return;
    const diagrams = c.diagrams as unknown;
    if (isRecord(diagrams)) {
      check(out, diagrams, DIAGRAMS_KEYS, `${prefix}diagrams`, LAYER_HINTS);
      checkLayer(out, diagrams, `${prefix}diagrams`);
      check(out, diagrams.print, DIAGRAM_PRINT_KEYS, `${prefix}diagrams.print`);
      checkClasses(out, diagrams.classes, `${prefix}diagrams.classes`);
      checkTypes(out, diagrams.types, `${prefix}diagrams.types`);
    }
    const themes = c.diagramThemes as unknown;
    if (Array.isArray(themes)) themes.forEach((t: unknown, i) => {
      const at = `${prefix}diagramThemes[${i}]`;
      check(out, t, DIAGRAM_THEME_KEYS, at, LAYER_HINTS);
      if (!isRecord(t)) return;
      checkLayer(out, t, at);
      check(out, t.grid, DIAGRAM_GRID_KEYS, `${at}.grid`);
      checkClasses(out, t.classes, `${at}.classes`);
      checkTypes(out, t.types, `${at}.types`);
    });
    check(out, c.page, PAGE_KEYS, `${prefix}page`);
    check(out, c.layout, LAYOUT_KEYS, `${prefix}layout`);
    check(out, c.bodyText, BODY_TEXT_KEYS, `${prefix}bodyText`);
    check(out, c.markdown, MARKDOWN_KEYS, `${prefix}markdown`);
    check(out, c.math, MATH_KEYS, `${prefix}math`);
    check(out, c.footnotes, FOOTNOTES_KEYS, `${prefix}footnotes`);
    check(out, c.links, LINKS_KEYS, `${prefix}links`);
    check(out, c.tableStyle, TABLE_STYLE_KEYS, `${prefix}tableStyle`);
    check(out, c.captionStyle, CAPTION_STYLE_KEYS, `${prefix}captionStyle`);
  };
  level(config, '');
  level(config.htmlViewer?.overrides, 'htmlViewer.overrides.');
  return out;
}
