/**
 * What the layout worker measures text with: the font files with
 * HarfBuzz, as the CLI and Node do, so a book breaks into the same lines
 * in every browser and on every OS (#1937, the default since #1945); or
 * the browser's canvas, as up to 1.118, kept for one release.
 *
 * The canvas when `localStorage.postextMeasure` is `'canvas'` or the
 * page's address carries `?measure=canvas` (`?measure=harfbuzz` overrides
 * the stored value): a way to compare the two, not a setting of the
 * interface. Read once, when the worker starts.
 */

import type { MeasureMode } from 'postext/worker';
import { hasWindow } from '../env/window.js';

const STORAGE_KEY = 'postextMeasure';

export function layoutMeasure(): MeasureMode {
  if (!hasWindow()) return 'harfbuzz';
  try {
    const query = /[?&]measure=(harfbuzz|canvas)(&|$)/.exec(window.location.search)?.[1];
    const chosen = query ?? window.localStorage.getItem(STORAGE_KEY);
    return chosen === 'canvas' ? 'canvas' : 'harfbuzz';
  } catch {
    return 'harfbuzz';
  }
}

/** Measure with `measure` on later visits (from the console, or a test). */
export function setLayoutMeasure(measure: MeasureMode): void {
  try {
    if (measure === 'canvas') window.localStorage.setItem(STORAGE_KEY, measure);
    else window.localStorage.removeItem(STORAGE_KEY);
  } catch {
    /* storage unavailable */
  }
}
