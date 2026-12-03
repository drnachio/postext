/**
 * Merging box styles in one call (#1757): the configuration and the
 * chapters' Markdown once each group's `merge` styles are folded into its
 * `keep` style, for a host to show and a person to accept. The Sandbox's
 * Frame styles section and its agent tools compose the same pieces
 * (`frameStyleLibrary`, `placesToKeep`, `planMerges`), writing the plan
 * through their own history instead.
 */

import type { PostextConfig } from '../../index.js';
import { bookCompareOptions, frameStyleLibrary } from './library.js';
import type { CompareOptions } from './styleCompare.js';
import { placesToKeep, planMerges, rewrittenTexts, type FrameRewrite, type MergeGroup } from './styleMerge.js';
import type { UsageChapter } from './styleUsage.js';

export interface MergeFrameStylesOptions extends CompareOptions {
  /** The language the styles' continuation strings are resolved in. */
  locale?: string;
  /** With `ignorePosition`: a style whose `:::callout` boxes stand elsewhere than
   *  the kept style's stays with only its place, based on the kept style,
   *  so no box moves (default true). */
  keepPlaces?: boolean;
}

export interface MergeFrameStylesResult {
  /** `config` with the merged styles gone, and every template frame and
   *  exercise setting that named one naming the kept style. */
  config: PostextConfig;
  /** The chapters whose fences changed, with their new Markdown; the
   *  others are left out. */
  chapters: { id: string; markdown: string }[];
  /** The styles merged away. */
  merged: string[];
  /** Styles kept for the place of their boxes (`keepPlaces`). */
  stays: string[];
  /** The template frames rewritten. */
  frames: FrameRewrite[];
  /** `:::callout` fences rewritten, all chapters together. */
  fenceCount: number;
}

/** Each group's `merge` styles folded into its `keep` style. A book with
 *  no styles of its own (the built-in list) has nothing to merge: the
 *  configuration comes back as it was. An id the book has not throws. */
export function mergeFrameStyles(
  config: PostextConfig,
  chapters: readonly UsageChapter[],
  groups: readonly MergeGroup[],
  options: MergeFrameStylesOptions = {},
): MergeFrameStylesResult {
  const { locale, keepPlaces, ...compare } = options;
  if (!config.calloutStyles || groups.length === 0) return { config, chapters: [], merged: [], stays: [], frames: [], fenceCount: 0 };
  const library = frameStyleLibrary(config, chapters, compare, locale);
  const ids = new Set(library.styles.map((s) => s.id));
  for (const g of groups) {
    for (const id of [g.keep, ...g.merge]) {
      if (!ids.has(id)) throw new Error(`mergeFrameStyles: the book has no callout style ${JSON.stringify(id)}`);
    }
  }
  const places = compare.ignorePosition === true && keepPlaces !== false ? placesToKeep(groups, library, bookCompareOptions(config)) : undefined;
  const plan = planMerges(config, library.styles, chapters, groups, places);
  const next: PostextConfig = { ...config, calloutStyles: plan.calloutStyles.length > 0 ? plan.calloutStyles : undefined };
  if (plan.pageTemplates !== config.pageTemplates) next.pageTemplates = plan.pageTemplates;
  if ('exerciseStyles' in plan) next.exerciseStyles = plan.exerciseStyles;
  if ('exercises' in plan) next.exercises = plan.exercises;
  const texts = rewrittenTexts(chapters, plan);
  return {
    config: next,
    chapters: [...texts].map(([id, markdown]) => ({ id, markdown })),
    merged: plan.from,
    stays: plan.stays,
    frames: plan.frames,
    fenceCount: plan.fenceCount,
  };
}
