// Which of the sheet's guides show over the preview (#1776); the guides
// themselves are the engine's (`coverGuideShapes`), the proof PNG paints
// the same.

import { useSyncExternalStore } from 'react';
import type { GuideFamily } from 'postext/production';

export { coverGuideShapes, GUIDE_COLOR, GUIDE_FAMILIES, paintGuides, type GuideFamily, type GuideShape } from 'postext/production';

/** Which guides show: all of them while the designer is open, else only
 *  when asked; each family on or off. */
export interface GuidesState {
  shown: boolean;
  families: Readonly<Record<GuideFamily, boolean>>;
}

let guides: GuidesState = { shown: false, families: { trim: true, folds: true, safe: true, barcode: true } };
const listeners = new Set<() => void>();
const subscribe = (cb: () => void) => {
  listeners.add(cb);
  return () => listeners.delete(cb);
};
const get = () => guides;
export const getGuides = get;

export function setGuides(next: { shown?: boolean; families?: Partial<Record<GuideFamily, boolean>> }): void {
  guides = { shown: next.shown ?? guides.shown, families: { ...guides.families, ...next.families } };
  for (const cb of listeners) cb();
}

export function useGuides(): GuidesState {
  return useSyncExternalStore(subscribe, get, get);
}
