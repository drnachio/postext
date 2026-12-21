// The keys each settings object has, checked against its type, and the
// warning for a key it does not have (#1276: split out of configWarnings.ts).
import type { HeadingsConfig, CodeStyleConfig, ComicsConfig, PostextConfig } from '../../types.js';
import type { ConfigWarning } from '../../vdt.js';
import { type UnknownKey, unknownKeysOf, CONFIG_KEYS, DOTTED_PATH } from '../../design/elementKeys.js';
import { closestKey } from '../../util/closestKey.js';
import { tabStopLists, dropCapSettings } from './choices.js';
import { TOP_LEVEL_HINTS } from './sectionKeys.js';
import {
  HEADINGS_KEYS, BALANCING_KEYS, HEADING_LEVEL_KEYS, HEADING_STYLE_KEYS, PARAGRAPH_STYLE_KEYS,
  DROP_CAP_KEYS, DROP_CAP_LEAD_IN_KEYS, TAB_STOP_KEYS, CANVAS_VIEWER_KEYS, CHECKS_KEYS,
  CONTENT_IN_CONFIG_KEYS, LINE_NUMBERS_KEYS, CODE_STYLE_KEYS, CODE_CALLOUTS_KEYS,
  CODE_CALLOUT_LIST_KEYS, CODE_TOKEN_STYLE_KEYS, INLINE_CODE_KEYS, CODE_TOKEN_KIND_KEYS,
  COMICS_KEYS, COMICS_FRAME_KEYS, COMICS_GUTTER_KEYS, PANEL_STYLE_KEYS, NAMED_PANEL_STYLE_KEYS,
  LETTERING_KEYS, BALLOON_STYLE_KEYS, CAST_KEYS,
} from './keyTables.js';

/**
 * Keys the heading settings do not have (EF-83), or a paragraph style
 * (EF-173): the engine reads the settings it knows and drops the rest, so
 * a misspelt or invented one (`letterSpacng`, `tracking`, a paragraph
 * style's `fontStyle`) used to change nothing without a word. The
 * `headings` section, its `balancing` and `levels`, every heading style
 * and every paragraph style are checked, in the document config and in
 * `htmlViewer.overrides`.
 */
export function collectUnknownKeyWarnings(config: PostextConfig): ConfigWarning[] {
  const out: ConfigWarning[] = [];
  const check = (node: unknown, known: Record<string, true>, path: string): void => {
    if (!node || typeof node !== 'object' || Array.isArray(node)) return;
    const names = Object.keys(known);
    for (const [key, value] of Object.entries(node)) {
      // A key set to `undefined` sets nothing either way.
      if (value === undefined || Object.prototype.hasOwnProperty.call(known, key)) continue;
      const suggestion = closestKey(key, names);
      out.push({ kind: 'unknownConfigKey', path: `${path}.${key}`, value: key, used: '', ...(suggestion ? { suggestion } : {}) });
    }
  };
  const checkConfig = (c: Pick<PostextConfig, 'headings' | 'headingStyles' | 'paragraphStyles'> | undefined, prefix: string): void => {
    if (!c) return;
    const headings = c.headings as unknown;
    if (headings && typeof headings === 'object' && !Array.isArray(headings)) {
      const h = headings as HeadingsConfig;
      check(h, HEADINGS_KEYS, `${prefix}headings`);
      check(h.balancing, BALANCING_KEYS, `${prefix}headings.balancing`);
      if (Array.isArray(h.levels)) h.levels.forEach((l, i) => check(l, HEADING_LEVEL_KEYS, `${prefix}headings.levels[${i}]`));
    }
    if (Array.isArray(c.headingStyles)) c.headingStyles.forEach((s, i) => check(s, HEADING_STYLE_KEYS, `${prefix}headingStyles[${i}]`));
    if (Array.isArray(c.paragraphStyles)) c.paragraphStyles.forEach((s, i) => check(s, PARAGRAPH_STYLE_KEYS, `${prefix}paragraphStyles[${i}]`));
  };
  checkConfig(config, '');
  checkConfig(config.htmlViewer?.overrides, 'htmlViewer.overrides.');
  // The config's own keys (#1122), and those of the HTML viewer's
  // overrides (a config without `htmlViewer`).
  const top: UnknownKey[] = [];
  unknownKeysOf(config, CONFIG_KEYS, '', DOTTED_PATH, top);
  const overrideKeys: Record<string, true> = Object.fromEntries(Object.keys(CONFIG_KEYS).filter((k) => k !== 'htmlViewer').map((k) => [k, true as const]));
  unknownKeysOf(config.htmlViewer?.overrides, overrideKeys, 'htmlViewer.overrides', DOTTED_PATH, top);
  for (const k of top) {
    // `$schema` names the JSON Schema an editor checks the file with (#2427).
    if (k.path === '$schema') continue;
    // The sections headless configs most often misname (#2427): `code` for
    // `codeStyle`, `table` for `tableStyle`…
    const key = k.path.startsWith('htmlViewer.overrides.') ? k.path.slice('htmlViewer.overrides.'.length) : k.path;
    const suggestion = Object.prototype.hasOwnProperty.call(TOP_LEVEL_HINTS, key) ? TOP_LEVEL_HINTS[key] : k.suggestion;
    out.push({ kind: 'unknownConfigKey', path: k.path, value: k.value, used: '', ...(suggestion ? { suggestion } : {}) });
  }
  for (const { stops, path } of tabStopLists(config)) stops.forEach((st, i) => check(st, TAB_STOP_KEYS, `${path}[${i}]`));
  for (const { cap, path } of dropCapSettings(config)) {
    check(cap, DROP_CAP_KEYS, path);
    check(cap.leadIn, DROP_CAP_LEAD_IN_KEYS, `${path}.leadIn`);
  }
  check(config.lineNumbers, LINE_NUMBERS_KEYS, 'lineNumbers');
  check(config.canvasViewer, CANVAS_VIEWER_KEYS, 'canvasViewer');
  // The checks of the configuration (#849).
  check(config.checks, CHECKS_KEYS, 'checks');
  check(config.checks?.contentInConfig, CONTENT_IN_CONFIG_KEYS, 'checks.contentInConfig');
  // Code listings (#624): the section, its token kinds and inline code.
  const codeStyle = config.codeStyle as unknown;
  if (codeStyle && typeof codeStyle === 'object' && !Array.isArray(codeStyle)) {
    const c = codeStyle as CodeStyleConfig;
    check(c, CODE_STYLE_KEYS, 'codeStyle');
    check(c.tokens, CODE_TOKEN_KIND_KEYS, 'codeStyle.tokens');
    if (c.tokens && typeof c.tokens === 'object') {
      for (const [kind, look] of Object.entries(c.tokens)) {
        if (Object.prototype.hasOwnProperty.call(CODE_TOKEN_KIND_KEYS, kind)) check(look, CODE_TOKEN_STYLE_KEYS, `codeStyle.tokens.${kind}`);
      }
    }
    check(c.inline, INLINE_CODE_KEYS, 'codeStyle.inline');
    check(c.callouts, CODE_CALLOUTS_KEYS, 'codeStyle.callouts');
    check(c.callouts?.list, CODE_CALLOUT_LIST_KEYS, 'codeStyle.callouts.list');
  }
  // Comics: the section, its frame, gutters, panel styles, lettering,
  // balloon styles and cast.
  const comics = config.comics as unknown;
  if (comics && typeof comics === 'object' && !Array.isArray(comics)) {
    const c = comics as ComicsConfig;
    check(c, COMICS_KEYS, 'comics');
    check(c.frame, COMICS_FRAME_KEYS, 'comics.frame');
    check(c.gutter, COMICS_GUTTER_KEYS, 'comics.gutter');
    check(c.panel, PANEL_STYLE_KEYS, 'comics.panel');
    if (Array.isArray(c.panelStyles)) c.panelStyles.forEach((s, i) => check(s, NAMED_PANEL_STYLE_KEYS, `comics.panelStyles[${i}]`));
    check(c.lettering, LETTERING_KEYS, 'comics.lettering');
    if (Array.isArray(c.balloonStyles)) c.balloonStyles.forEach((s, i) => check(s, BALLOON_STYLE_KEYS, `comics.balloonStyles[${i}]`));
    if (Array.isArray(c.cast)) c.cast.forEach((s, i) => check(s, CAST_KEYS, `comics.cast[${i}]`));
  }
  return out;
}
