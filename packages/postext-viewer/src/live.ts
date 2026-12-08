/**
 * Options that change on a live viewer (#1797): which of those given
 * differ from what the viewer has, and what each change asks to be done
 * again. Pure, so it is tested without a browser.
 */
import type { ViewerLiveOptions, ViewerOptions } from './types.js';
import { sameValue } from './alike.js';

export type LiveKey = keyof ViewerLiveOptions;

/** What a change of options needs done again. */
export interface OptionEffects {
  /** Make or drop the caret (`caret`, `selectable`). */
  caret: boolean;
  /** Name and dress the viewer, the pages and the marks again. */
  labels: boolean;
  /** Lay the marks out again, with their keyboard stops and painting. */
  marks: boolean;
  /** Find the selection and the caret on the pages again. */
  selection: boolean;
  /** Lay the pages out again, keeping the place in view. */
  layout: boolean;
  /** Paint the pages again. */
  pages: boolean;
  /** Open and release pages for the painted window. */
  window: boolean;
}

/** Options that hold plain data: equal contents are no change, so a host
 *  may give a new object each time. None and an empty one are the same. */
const DATA: ReadonlySet<LiveKey> = new Set(['render', 'labels', 'geometry', 'marks']);

/** The options of `change` whose value is another than the one held. */
export function changedOptions(held: ViewerOptions, change: ViewerLiveOptions): LiveKey[] {
  return (Object.keys(change) as LiveKey[]).filter((key) => {
    const a = held[key];
    const b = change[key];
    return DATA.has(key) ? !sameValue(a ?? {}, b ?? {}) : a !== b;
  });
}

const EFFECTS: Record<LiveKey, (keyof OptionEffects)[]> = {
  selectable: ['caret'],
  caret: ['caret'],
  controlledSelection: [],
  clickDistance: [],
  copyText: [],
  labels: ['labels'],
  geometry: ['marks', 'selection'],
  marks: ['marks'],
  trim: ['layout', 'pages'],
  gap: ['layout'],
  minZoom: ['layout'],
  maxZoom: ['layout'],
  render: ['pages'],
  paintPage: ['pages'],
  paintsPage: ['pages'],
  overscan: ['window'],
  pageAttributes: ['labels'],
  landmark: ['labels'],
  focusable: ['labels'],
  zoomKeys: [],
  zoomWheel: [],
  spread: ['layout', 'labels'],
  editable: ['caret'],
  composition: [],
};

export const LIVE_KEYS = Object.keys(EFFECTS) as LiveKey[];

export function effectsOf(keys: readonly LiveKey[]): OptionEffects {
  const out: OptionEffects = { caret: false, labels: false, marks: false, selection: false, layout: false, pages: false, window: false };
  for (const key of keys) for (const effect of EFFECTS[key] ?? []) out[effect] = true;
  return out;
}
