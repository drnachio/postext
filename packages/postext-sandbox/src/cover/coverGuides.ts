// Which of the sheet's guides show over the preview (#1776); the guides
// themselves are the engine's (`coverGuideShapes`), the proof PNG paints
// the same. The bleed edge (#1799) is off until it is switched on.

import { useSyncExternalStore } from 'react';
import { DEFAULT_GUIDE_FAMILIES, GUIDE_FAMILIES, type GuideFamily } from 'postext/production';

export { coverGuideShapes, DEFAULT_GUIDE_FAMILIES, GUIDE_COLOR, GUIDE_FAMILIES, paintGuides, type GuideFamily, type GuideShape } from 'postext/production';

/** Which guides show: all of them while the designer is open, else only
 *  when asked; each family on or off. */
export interface GuidesState {
  shown: boolean;
  families: Readonly<Record<GuideFamily, boolean>>;
}

/** Each family on or off: the ones named, or the engine's default set. */
export const familySwitches = (on: readonly GuideFamily[] = DEFAULT_GUIDE_FAMILIES): Record<GuideFamily, boolean> =>
  Object.fromEntries(GUIDE_FAMILIES.map((f) => [f, on.includes(f)])) as Record<GuideFamily, boolean>;

/** The families that are on, for `coverGuideShapes`. */
export const shownFamilies = (families: GuidesState['families']): GuideFamily[] => GUIDE_FAMILIES.filter((f) => families[f]);

let guides: GuidesState = { shown: false, families: familySwitches() };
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
