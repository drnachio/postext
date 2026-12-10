/**
 * What the layout worker measures text with (#1944): the browser's canvas,
 * the default up to #1945, or the font files with HarfBuzz, as the CLI
 * does, so a book breaks into the same lines in every browser and in the
 * CLI on every OS (#1937).
 *
 * HarfBuzz when `localStorage.postextMeasure` is `'harfbuzz'` or the
 * page's address carries `?measure=harfbuzz` (`?measure=canvas` overrides
 * the stored value): a way to compare the two, not a setting of the
 * interface. Read once, when the worker starts.
 */

import type { MeasureMode } from 'postext/worker';
import { hasWindow } from '../env/window.js';

const STORAGE_KEY = 'postextMeasure';

export function layoutMeasure(): MeasureMode {
  if (!hasWindow()) return 'canvas';
  try {
    const query = /[?&]measure=(harfbuzz|canvas)(&|$)/.exec(window.location.search)?.[1];
    const chosen = query ?? window.localStorage.getItem(STORAGE_KEY);
    return chosen === 'harfbuzz' ? 'harfbuzz' : 'canvas';
  } catch {
    return 'canvas';
  }
}

/** Measure with `measure` on later visits (from the console, or a test). */
export function setLayoutMeasure(measure: MeasureMode): void {
  try {
    if (measure === 'harfbuzz') window.localStorage.setItem(STORAGE_KEY, measure);
    else window.localStorage.removeItem(STORAGE_KEY);
  } catch {
    /* storage unavailable */
  }
}
